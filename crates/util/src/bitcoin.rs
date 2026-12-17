//! The Bitcoin price, for pricing Lightning invoices in dollars.

use std::time::Duration;

use anyhow::{Result, anyhow};

/// Convert US cents to millisatoshis at the current spot price, rounded to a whole
/// satoshi, since wallets refuse to invoice a fraction of one.
pub async fn usd_cents_to_msats(cents: i64) -> Result<u64> {
    Ok(cents_to_msats(cents, get_usd_price().await?))
}

fn cents_to_msats(cents: i64, usd_price: f64) -> u64 {
    let usd = cents as f64 / 100.0;
    (usd / usd_price * 100_000_000.0).round() as u64 * 1000
}

#[derive(serde::Deserialize)]
struct CoinbaseSpotPriceResponse {
    data: CoinbaseSpotPriceData,
}

#[derive(serde::Deserialize)]
struct CoinbaseSpotPriceData {
    amount: String,
}

/// The current Bitcoin spot price in US dollars, from Coinbase.
async fn get_usd_price() -> Result<f64> {
    let resp = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?
        .get("https://api.coinbase.com/v2/prices/BTC-USD/spot")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_priced_in_whole_satoshis() {
        assert_eq!(cents_to_msats(8000, 86_543.21), 92_439_000);
    }
}
