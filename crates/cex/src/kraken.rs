use anyhow::{Context, Result};
use async_trait::async_trait;
use crate::client::{CexBalance, CexClient};

pub struct KrakenClient {
    http: reqwest::Client,
    api_key: String,
    api_secret: String,
}

impl KrakenClient {
    pub fn new(api_key: String, api_secret: String) -> Self {
        Self { http: reqwest::Client::new(), api_key, api_secret }
    }
}

#[async_trait]
impl CexClient for KrakenClient {
    fn exchange_name(&self) -> &str { "kraken" }

    async fn get_balances(&self) -> Result<Vec<CexBalance>> {
        // TODO: implement Kraken private API with nonce + HMAC-SHA512 signing.
        Err(anyhow::anyhow!("Kraken not yet implemented"))
    }

    async fn withdraw(&self, _asset: &str, _amount: &str, _addr: &str, _net: Option<&str>) -> Result<String> {
        Err(anyhow::anyhow!("Kraken withdraw not yet implemented"))
    }
}
