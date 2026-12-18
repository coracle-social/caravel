//! A fake of Coinbase's spot price API, quoting one fixed Bitcoin price.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use caravel_util::bitcoin::Bitcoin;
use serde_json::{Value, json};

pub struct FakeBitcoin {
    url: String,
}

impl FakeBitcoin {
    /// A price API quoting a bitcoin at `usd_price` dollars.
    pub async fn start(usd_price: f64) -> Self {
        let router = Router::new()
            .route("/prices/BTC-USD/spot", get(get_spot_price))
            .with_state(usd_price);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        Self { url }
    }

    pub fn bitcoin(&self) -> Bitcoin {
        Bitcoin::with_api(&self.url)
    }
}

async fn get_spot_price(State(usd_price): State<f64>) -> Json<Value> {
    Json(json!({ "data": { "amount": usd_price.to_string() } }))
}
