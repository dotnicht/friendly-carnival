use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const ONEINCH_API: &str = "https://api.1inch.dev/swap/v6.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OneInchQuote {
    pub dst_amount: String,
    pub gas: u64,
}

pub struct OneInchClient {
    http: reqwest::Client,
    api_key: String,
}

impl OneInchClient {
    pub fn new(api_key: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key,
        }
    }

    pub async fn get_quote(
        &self,
        chain_id: u64,
        src_token: &str,
        dst_token: &str,
        amount: &str,
    ) -> Result<OneInchQuote> {
        let url = format!(
            "{ONEINCH_API}/{chain_id}/quote?src={src_token}&dst={dst_token}&amount={amount}"
        );
        self.http
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .send()
            .await
            .context("1inch request")?
            .json()
            .await
            .context("1inch parse")
    }
}
