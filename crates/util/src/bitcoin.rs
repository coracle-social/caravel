//! The Bitcoin price, from Coinbase's spot price API, for pricing Lightning
//! invoices in dollars.

use std::time::Duration;

use anyhow::{Result, anyhow};

const COINBASE_API: &str = "https://api.coinbase.com/v2";

/// How long a price lookup may take, so a hung one can't stall billing.
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Bitcoin {
    http: reqwest::Client,
    api: String,
}

#[derive(serde::Deserialize)]
struct CoinbaseSpotPriceResponse {
    data: CoinbaseSpotPriceData,
}

#[derive(serde::Deserialize)]
struct CoinbaseSpotPriceData {
    amount: String,
}

impl Bitcoin {
    pub fn new() -> Self {
        Self::with_api(COINBASE_API)
    }

    /// A client of a Coinbase-compatible API at `api`, such as a fake in tests.
    pub fn with_api(api: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(TIMEOUT)
                .build()
                .expect("a client with a timeout builds"),
            api: api.trim_end_matches('/').to_string(),
        }
    }

    /// Convert US cents to millisatoshis at the current spot price, rounded to a
    /// whole satoshi, since wallets refuse to invoice a fraction of one.
    pub async fn usd_cents_to_msats(&self, cents: i64) -> Result<u64> {
        Ok(cents_to_msats(cents, self.get_usd_price().await?))
    }

    /// The current Bitcoin spot price in US dollars.
    async fn get_usd_price(&self) -> Result<f64> {
        let resp = self
            .http
            .get(format!("{}/prices/BTC-USD/spot", self.api))
            .send()
            .await?;
        let body: CoinbaseSpotPriceResponse = resp.error_for_status()?.json().await?;

        body.data
            .amount
            .parse::<f64>()
            .ok()
            .filter(|price| price.is_finite() && *price > 0.0)
            .ok_or_else(|| anyhow!("invalid BTC spot quote: {}", body.data.amount))
    }
}

impl Default for Bitcoin {
    fn default() -> Self {
        Self::new()
    }
}

fn cents_to_msats(cents: i64, usd_price: f64) -> u64 {
    let usd = cents as f64 / 100.0;
    (usd / usd_price * 100_000_000.0).round() as u64 * 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_priced_in_whole_satoshis() {
        assert_eq!(cents_to_msats(8000, 86_543.21), 92_439_000);
    }
}
