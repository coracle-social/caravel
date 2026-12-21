//! Nostr Wallet Connect (NIP-47): asking a wallet over its relays to make an
//! invoice, pay one, or say whether one is settled. Requests and responses are
//! NIP-04 encrypted between the connection's secret and the wallet's key.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use aes::Aes256;
use anyhow::{Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use coracle_lib::encryption::shared_secret;
use coracle_lib::events::{Event, EventContent};
use coracle_lib::filters::Filter;
use coracle_lib::keys::{PublicKey, SecretKey};
use coracle_lib::tags::Tags;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::nostr::Client;

/// How long to wait for a wallet to answer, unless it was built to wait otherwise.
const TIMEOUT: Duration = Duration::from_secs(60);

const REQUEST: u16 = 23194;
const RESPONSE: u16 = 23195;

/// A wallet reached through a `nostr+walletconnect://` url: the platform's own,
/// which issues invoices, or a tenant's, which pays them.
#[derive(Clone)]
pub struct Wallet {
    wallet: PublicKey,
    relays: Vec<String>,
    secret: SecretKey,
    client: Client,
    timeout: Duration,
}

/// How a wallet answered being asked to pay an invoice.
#[derive(Debug)]
pub enum Payment {
    /// It says it paid, which only the invoice's issuer can confirm.
    Sent,
    /// It refused, with this NIP-47 error, so nothing was paid.
    Refused(String),
}

/// A wallet's answer: the result, or the NIP-47 error it refused with.
#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<ResponseError>,
}

#[derive(Deserialize)]
struct ResponseError {
    code: String,
    message: String,
}

impl Response {
    /// The result, failing on a refusal as on an answer without one.
    fn into_result(self) -> Result<Value> {
        if let Some(error) = self.error {
            bail!("{}: {}", error.code, error.message);
        }
        self.result
            .ok_or_else(|| anyhow!("the wallet answered without a result"))
    }
}

impl Wallet {
    pub fn from_url(url: &str) -> Result<Self> {
        Self::at(url, Client::new)
    }

    /// A wallet whose relays may be on local addresses, for tests' wallets on loopback.
    pub fn allowing_private(url: &str) -> Result<Self> {
        Self::at(url, Client::allowing_private)
    }

    /// Another wallet, at `url`, whose relays are reached and answers awaited as this
    /// one's are.
    pub fn connect(&self, url: &str) -> Result<Self> {
        Self::at(url, |secret| self.client.with_key(secret))
            .map(|wallet| wallet.with_timeout(self.timeout))
    }

    /// This wallet, waiting `timeout` for each answer.
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }

    fn at(url: &str, client: impl FnOnce(SecretKey) -> Client) -> Result<Self> {
        let parsed = url::Url::parse(url)?;
        if parsed.scheme() != "nostr+walletconnect" {
            bail!("not a nostr+walletconnect url");
        }
        let wallet = PublicKey::from_hex(parsed.host_str().unwrap_or_default())?;

        let mut relays = Vec::new();
        let mut secret = None;
        for (key, value) in parsed.query_pairs() {
            match key.as_ref() {
                "relay" => relays.push(value.to_string()),
                "secret" => secret = Some(SecretKey::from_hex(&value)?),
                _ => {}
            }
        }
        let secret = secret.ok_or_else(|| anyhow!("the url has no secret"))?;
        if relays.is_empty() {
            bail!("the url has no relay");
        }

        Ok(Self {
            wallet,
            relays,
            client: client(secret.clone()),
            secret,
            timeout: TIMEOUT,
        })
    }

    /// A Lightning invoice for `amount_msats`, payable for `expiry_secs`.
    pub async fn make_invoice(
        &self,
        amount_msats: u64,
        description: &str,
        expiry_secs: u64,
        now: i64,
    ) -> Result<String> {
        let params = json!({
            "amount": amount_msats,
            "description": description,
            "expiry": expiry_secs,
        });
        let result = self
            .call("make_invoice", params, now)
            .await
            .and_then(Response::into_result)
            .map_err(|error| anyhow!("failed to create invoice: {error}"))?;
        result["invoice"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| anyhow!("the wallet's answer has no invoice"))
    }

    /// Pay an invoice, saying whether the wallet says it paid or refused. Fails when
    /// no answer comes or it can't be read, so whether the wallet paid is unknown.
    pub async fn pay_invoice(&self, bolt11: &str, now: i64) -> Result<Payment> {
        match self
            .call("pay_invoice", json!({ "invoice": bolt11 }), now)
            .await?
        {
            Response {
                error: Some(error), ..
            } => Ok(Payment::Refused(format!(
                "{}: {}",
                error.code, error.message
            ))),
            response => response.into_result().map(|_| Payment::Sent),
        }
    }

    /// Whether an invoice this wallet issued has been paid.
    pub async fn is_settled(&self, bolt11: &str, now: i64) -> Result<bool> {
        let result = self
            .call("lookup_invoice", json!({ "invoice": bolt11 }), now)
            .await
            .and_then(Response::into_result)
            .map_err(|error| anyhow!("failed to lookup invoice: {error}"))?;
        Ok(result["state"] == "settled" || result["settled_at"].as_i64().is_some())
    }

    /// Ask the wallet to run `method`, returning its answer.
    async fn call(&self, method: &str, params: Value, now: i64) -> Result<Response> {
        let content = nip04_encrypt(
            &self.secret,
            &self.wallet,
            &json!({ "method": method, "params": params }).to_string(),
        );
        let hashed = EventContent::new()
            .with_content(content)
            .with_tags(Tags::new().add("p", [self.wallet.to_hex()]))
            .with_kind(REQUEST)
            .with_created_at(now)
            .with_pubkey(self.secret.public_key())
            .with_id();
        let sig = self.secret.sign(&hashed.id.to_bytes());
        let request: Event = hashed.with_sig(sig);

        let reply = Filter {
            authors: Some(BTreeSet::from([self.wallet])),
            kinds: Some(BTreeSet::from([RESPONSE])),
            tags: BTreeMap::from([("#e".to_string(), BTreeSet::from([request.id.to_hex()]))]),
            ..Default::default()
        };
        let answer = self
            .client
            .request(&self.relays, &request, &reply, now, self.timeout)
            .await?;

        let plaintext = nip04_decrypt(&self.secret, &self.wallet, &answer.content)?;
        Ok(serde_json::from_str(&plaintext)?)
    }
}

type Encryptor = cbc::Encryptor<Aes256>;
type Decryptor = cbc::Decryptor<Aes256>;

/// NIP-04: AES-256-CBC under the raw ECDH secret, as `<base64>?iv=<base64>`.
fn nip04_encrypt(secret: &SecretKey, peer: &PublicKey, plaintext: &str) -> String {
    let key = shared_secret(secret, peer);
    let iv: [u8; 16] = rand::random();
    let ciphertext = Encryptor::new(&key.into(), &iv.into())
        .encrypt_padded_vec_mut::<Pkcs7>(plaintext.as_bytes());
    format!("{}?iv={}", BASE64.encode(ciphertext), BASE64.encode(iv))
}

fn nip04_decrypt(secret: &SecretKey, peer: &PublicKey, payload: &str) -> Result<String> {
    let (ciphertext, iv) = payload
        .split_once("?iv=")
        .ok_or_else(|| anyhow!("not a NIP-04 payload"))?;
    let ciphertext = BASE64.decode(ciphertext)?;
    let iv: [u8; 16] = BASE64
        .decode(iv)?
        .try_into()
        .map_err(|_| anyhow!("a NIP-04 iv is 16 bytes"))?;
    let key = shared_secret(secret, peer);
    let plaintext = Decryptor::new(&key.into(), &iv.into())
        .decrypt_padded_vec_mut::<Pkcs7>(&ciphertext)
        .map_err(|_| anyhow!("the payload doesn't decrypt"))?;
    Ok(String::from_utf8(plaintext)?)
}

/// A Lightning network for tests: wallets reached through one relay on loopback,
/// which answers their requests itself. An invoice is paid when a wallet pays it,
/// unless that wallet only says it did, or when the test settles it.
#[cfg(feature = "testing")]
pub mod testing {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use coracle_lib::events::{Event, EventContent};
    use coracle_lib::keys::{PublicKey, SecretKey};
    use coracle_lib::tags::Tags;
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::net::TcpStream;
    use tokio::sync::Barrier;
    use tokio_tungstenite::tungstenite::Message;

    use super::{REQUEST, RESPONSE, nip04_decrypt, nip04_encrypt};

    /// How a wallet answers being asked to pay an invoice.
    #[derive(Clone, Copy)]
    pub enum Payer {
        /// Pays it, if it is unpaid.
        Honest,
        /// Says it paid, and doesn't.
        Liar,
        /// Refuses with a NIP-47 error, as a wallet that can't pay does.
        Broken,
        /// Never answers, as a wallet that is offline or whose answer is lost does.
        Silent,
    }

    #[derive(Default)]
    struct Network {
        wallets: HashMap<PublicKey, (SecretKey, Payer)>,
        /// Whether each invoice made on the network is paid.
        invoices: HashMap<String, bool>,
        /// The method of every request any wallet was sent.
        requests: Vec<String>,
        /// How many more requests to make an invoice to hold, and where they wait
        /// for each other.
        held_invoices: Option<(usize, Arc<Barrier>)>,
    }

    #[derive(Clone)]
    pub struct FakeLightning {
        relay: String,
        network: Arc<Mutex<Network>>,
    }

    impl FakeLightning {
        pub async fn start() -> Self {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let relay = format!("ws://{}", listener.local_addr().unwrap());
            let network: Arc<Mutex<Network>> = Arc::default();
            let shared = network.clone();
            tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    tokio::spawn(serve(stream, shared.clone()));
                }
            });
            Self { relay, network }
        }

        /// The connection url of a new wallet that pays as `payer` does.
        pub fn wallet(&self, payer: Payer) -> String {
            let wallet = SecretKey::generate();
            let url = format!(
                "nostr+walletconnect://{}?relay={}&secret={}",
                wallet.public_key().to_hex(),
                self.relay,
                SecretKey::generate().to_hex()
            );
            self.network
                .lock()
                .unwrap()
                .wallets
                .insert(wallet.public_key(), (wallet, payer));
            url
        }

        pub fn is_paid(&self, invoice: &str) -> bool {
            self.network.lock().unwrap().invoices[invoice]
        }

        /// Pay an invoice, as a payment that was in flight landing.
        pub fn settle(&self, invoice: &str) {
            self.network
                .lock()
                .unwrap()
                .invoices
                .insert(invoice.to_string(), true);
        }

        /// Hold the answers to the next `count` requests to make an invoice until all
        /// of them have arrived, as a slow wallet does for callers racing.
        pub fn hold_invoices(&self, count: usize) {
            self.network.lock().unwrap().held_invoices =
                Some((count, Arc::new(Barrier::new(count))));
        }

        /// How many requests to run `method` the network's wallets were sent.
        pub fn requests(&self, method: &str) -> usize {
            let network = self.network.lock().unwrap();
            network
                .requests
                .iter()
                .filter(|sent| *sent == method)
                .count()
        }
    }

    /// Act as the relay on one connection: every request is answered on the
    /// connection's subscription.
    async fn serve(stream: TcpStream, network: Arc<Mutex<Network>>) {
        let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
            return;
        };
        let mut subscription = Value::Null;
        while let Some(Ok(Message::Text(text))) = socket.next().await {
            let Ok(message) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let mut replies = Vec::new();
            match message[0].as_str() {
                Some("REQ") => {
                    subscription = message[1].clone();
                    replies.push(json!(["EOSE", subscription]));
                }
                Some("EVENT") => {
                    let request = &message[1];
                    replies.push(json!(["OK", request["id"], true, ""]));
                    if let Some(response) = respond(&network, request).await {
                        replies.push(json!(["EVENT", subscription, response]));
                    }
                }
                _ => {}
            }
            for reply in replies {
                if socket
                    .send(Message::Text(reply.to_string().into()))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        }
    }

    /// The response of the wallet a request names, as that wallet signs it, once any
    /// hold on it is released.
    async fn respond(network: &Mutex<Network>, request: &Value) -> Option<Event> {
        if request["kind"] != REQUEST {
            return None;
        }
        let wallet = request["tags"]
            .as_array()?
            .iter()
            .find(|tag| tag[0] == "p")
            .and_then(|tag| PublicKey::from_hex(tag[1].as_str()?).ok())?;
        let client = PublicKey::from_hex(request["pubkey"].as_str()?).ok()?;

        let (secret, response, hold) = {
            let mut network = network.lock().unwrap();
            let (secret, payer) = network.wallets.get(&wallet)?.clone();
            let call: Value = serde_json::from_str(
                &nip04_decrypt(&secret, &client, request["content"].as_str()?).ok()?,
            )
            .ok()?;
            let method = call["method"].as_str()?.to_string();
            let invoice = call["params"]["invoice"].as_str().unwrap_or_default();
            network.requests.push(method.clone());

            let failure = |code: &str, message: &str| json!({ "result_type": method, "error": { "code": code, "message": message } });
            let preimage =
                json!({ "result_type": method, "result": { "preimage": "00".repeat(32) } });
            let mut hold = None;
            let response = match method.as_str() {
                "make_invoice" => {
                    if let Some((count, barrier)) = network.held_invoices.take() {
                        hold = Some(barrier.clone());
                        network.held_invoices = (count > 1).then(|| (count - 1, barrier));
                    }
                    let made = format!("lnbcfake{}", network.invoices.len());
                    network.invoices.insert(made.clone(), false);
                    json!({ "result_type": method, "result": { "invoice": made } })
                }
                "lookup_invoice" => match network.invoices.get(invoice) {
                    Some(&paid) => json!({
                        "result_type": method,
                        "result": { "invoice": invoice, "state": if paid { "settled" } else { "pending" } },
                    }),
                    None => failure("NOT_FOUND", "no such invoice"),
                },
                "pay_invoice" => match payer {
                    Payer::Honest => match network.invoices.get_mut(invoice) {
                        Some(paid) if !*paid => {
                            *paid = true;
                            preimage
                        }
                        _ => failure("PAYMENT_FAILED", "the invoice can't be paid"),
                    },
                    Payer::Liar => preimage,
                    Payer::Broken => failure("INTERNAL", "the wallet is broken"),
                    Payer::Silent => return None,
                },
                _ => failure("NOT_IMPLEMENTED", "unknown method"),
            };
            (secret, response, hold)
        };

        if let Some(barrier) = hold {
            barrier.wait().await;
        }

        let hashed = EventContent::new()
            .with_content(nip04_encrypt(&secret, &client, &response.to_string()))
            .with_tags(
                Tags::new()
                    .add("e", [request["id"].as_str()?])
                    .add("p", [client.to_hex().as_str()]),
            )
            .with_kind(RESPONSE)
            .with_created_at(request["created_at"].as_i64()?)
            .with_pubkey(secret.public_key())
            .with_id();
        let sig = secret.sign(&hashed.id.to_bytes());
        Some(hashed.with_sig(sig))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nip04_round_trips_between_two_keys() {
        let alice = SecretKey::generate();
        let bob = SecretKey::generate();
        let payload = nip04_encrypt(&alice, &bob.public_key(), "pay me");
        assert_eq!(
            nip04_decrypt(&bob, &alice.public_key(), &payload).unwrap(),
            "pay me"
        );
    }

    #[test]
    fn a_wallet_url_names_its_wallet_relays_and_secret() {
        let wallet = SecretKey::generate().public_key().to_hex();
        let secret = SecretKey::generate().to_hex();
        let url = format!(
            "nostr+walletconnect://{wallet}?relay=wss%3A%2F%2Frelay.example&relay=wss%3A%2F%2Fother.example&secret={secret}&lud16=a%40b.c"
        );
        let parsed = Wallet::from_url(&url).unwrap();
        assert_eq!(parsed.wallet.to_hex(), wallet);
        assert_eq!(
            parsed.relays,
            ["wss://relay.example", "wss://other.example"]
        );
        assert!(Wallet::from_url("https://example.com").is_err());
    }

    #[tokio::test]
    async fn a_wallet_relay_on_a_local_address_is_never_dialed() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let relay = format!("ws://{}", listener.local_addr().unwrap());
        let url = format!(
            "nostr+walletconnect://{}?relay={relay}&secret={}",
            SecretKey::generate().public_key().to_hex(),
            SecretKey::generate().to_hex()
        );
        let error = Wallet::from_url(&url)
            .unwrap()
            .pay_invoice("lnbc1", 0)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("no public address"), "{error}");
    }
}
