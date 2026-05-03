use anyhow::{Context, Result};
use async_trait::async_trait;
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::HashMap;

use crate::client::{CexBalance, CexClient};

type HmacSha256 = Hmac<Sha256>;

const BINANCE_API: &str = "https://api.binance.com";

pub struct BinanceClient {
    http: reqwest::Client,
    api_key: String,
    api_secret: String,
}

impl BinanceClient {
    pub fn new(api_key: String, api_secret: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key,
            api_secret,
        }
    }

    fn sign(&self, query: &str) -> String {
        let mut mac =
            HmacSha256::new_from_slice(self.api_secret.as_bytes()).expect("HMAC key invalid");
        mac.update(query.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    async fn signed_get(&self, path: &str, params: &mut HashMap<&str, String>) -> Result<serde_json::Value> {
        let timestamp = Utc::now().timestamp_millis().to_string();
        params.insert("timestamp", timestamp);

        let query: String = params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");

        let sig = self.sign(&query);
        let url = format!("{BINANCE_API}{path}?{query}&signature={sig}");

        self.http
            .get(&url)
            .header("X-MBX-APIKEY", &self.api_key)
            .send()
            .await
            .context("Binance request")?
            .json()
            .await
            .context("Binance parse")
    }
}

#[async_trait]
impl CexClient for BinanceClient {
    fn exchange_name(&self) -> &str {
        "binance"
    }

    async fn get_balances(&self) -> Result<Vec<CexBalance>> {
        let mut params = HashMap::new();
        let resp = self.signed_get("/api/v3/account", &mut params).await?;

        let balances = resp["balances"]
            .as_array()
            .context("no balances array")?
            .iter()
            .filter_map(|b| {
                let free = b["free"].as_str()?.to_owned();
                let locked = b["locked"].as_str()?.to_owned();
                if free == "0.00000000" && locked == "0.00000000" {
                    return None;
                }
                Some(CexBalance {
                    asset: b["asset"].as_str()?.to_owned(),
                    free,
                    locked,
                    usd_value: None,
                })
            })
            .collect();

        Ok(balances)
    }

    async fn withdraw(
        &self,
        asset: &str,
        amount: &str,
        destination_address: &str,
        network: Option<&str>,
    ) -> Result<String> {
        let timestamp = Utc::now().timestamp_millis().to_string();
        let mut params = HashMap::new();
        params.insert("coin", asset.to_owned());
        params.insert("address", destination_address.to_owned());
        params.insert("amount", amount.to_owned());
        params.insert("timestamp", timestamp);
        if let Some(net) = network {
            params.insert("network", net.to_owned());
        }

        let query: String = params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");
        let sig = self.sign(&query);
        let url = format!("{BINANCE_API}/sapi/v1/capital/withdraw/apply?{query}&signature={sig}");

        let resp: serde_json::Value = self
            .http
            .post(&url)
            .header("X-MBX-APIKEY", &self.api_key)
            .send()
            .await
            .context("Binance withdraw request")?
            .json()
            .await
            .context("Binance withdraw parse")?;

        resp["id"]
            .as_str()
            .map(|s| s.to_owned())
            .context("no withdrawal ID in response")
    }
}
