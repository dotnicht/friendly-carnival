use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const LIFI_API: &str = "https://li.quest/v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiQuoteRequest {
    pub from_chain: String,
    pub to_chain: String,
    pub from_token: String,
    pub to_token: String,
    pub from_amount: String,
    pub from_address: String,
    pub to_address: Option<String>,
    /// Max slippage in percent (e.g. 0.5 for 0.5%).
    pub slippage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiRoute {
    pub id: String,
    pub from_amount: String,
    pub to_amount_min: String,
    pub to_amount: String,
    pub gas_cost_usd: String,
    pub steps: Vec<LifiStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiStep {
    pub id: String,
    #[serde(rename = "type")]
    pub step_type: String, // "swap" | "cross"
    pub tool: String,
    pub transaction_request: Option<LifiTransactionRequest>,
    pub estimate: LifiEstimate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiTransactionRequest {
    pub to: String,
    pub data: String,
    pub value: String,
    pub gas_limit: String,
    pub gas_price: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiEstimate {
    pub from_amount: String,
    pub to_amount: String,
    pub to_amount_min: String,
    pub fee_costs: Vec<LifiFeeCost>,
    pub gas_costs: Vec<LifiGasCost>,
    pub execution_duration: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiFeeCost {
    pub name: String,
    pub amount: String,
    pub amount_usd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifiGasCost {
    pub r#type: String,
    pub amount: String,
    pub amount_usd: String,
}

pub struct LifiClient {
    http: reqwest::Client,
    api_key: Option<String>,
}

impl LifiClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key: std::env::var("LIFI_API_KEY").ok(),
        }
    }

    fn build_request(&self, url: &str) -> reqwest::RequestBuilder {
        let req = self.http.get(url);
        if let Some(key) = &self.api_key {
            req.header("x-lifi-api-key", key)
        } else {
            req
        }
    }

    pub async fn get_quote(&self, req: &LifiQuoteRequest) -> Result<LifiRoute> {
        let url = format!(
            "{LIFI_API}/quote?fromChain={}&toChain={}&fromToken={}&toToken={}&fromAmount={}&fromAddress={}&slippage={}",
            req.from_chain,
            req.to_chain,
            req.from_token,
            req.to_token,
            req.from_amount,
            req.from_address,
            req.slippage,
        );

        let resp: serde_json::Value = self
            .build_request(&url)
            .send()
            .await
            .context("Li.Fi quote request failed")?
            .json()
            .await
            .context("Li.Fi quote parse failed")?;

        // Li.Fi returns either { id, steps, ... } or { message, code } on error.
        if let Some(msg) = resp.get("message") {
            anyhow::bail!("Li.Fi error: {msg}");
        }

        serde_json::from_value(resp).context("Li.Fi route deserialize")
    }

    pub async fn get_status(&self, tx_hash: &str, from_chain: &str) -> Result<String> {
        let url = format!("{LIFI_API}/status?txHash={tx_hash}&fromChain={from_chain}");
        let resp: serde_json::Value = self
            .build_request(&url)
            .send()
            .await
            .context("Li.Fi status request failed")?
            .json()
            .await?;
        Ok(resp["status"].as_str().unwrap_or("UNKNOWN").to_string())
    }
}

impl Default for LifiClient {
    fn default() -> Self {
        Self::new()
    }
}
