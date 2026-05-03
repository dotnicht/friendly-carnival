use anyhow::Result;
use async_trait::async_trait;
use crate::client::{CexBalance, CexClient};

pub struct OkxClient {
    http: reqwest::Client,
    api_key: String,
    api_secret: String,
    passphrase: String,
}

impl OkxClient {
    pub fn new(api_key: String, api_secret: String, passphrase: String) -> Self {
        Self { http: reqwest::Client::new(), api_key, api_secret, passphrase }
    }
}

#[async_trait]
impl CexClient for OkxClient {
    fn exchange_name(&self) -> &str { "okx" }

    async fn get_balances(&self) -> Result<Vec<CexBalance>> {
        // TODO: implement OKX REST API.
        Err(anyhow::anyhow!("OKX not yet implemented"))
    }

    async fn withdraw(&self, _asset: &str, _amount: &str, _addr: &str, _net: Option<&str>) -> Result<String> {
        Err(anyhow::anyhow!("OKX withdraw not yet implemented"))
    }
}
