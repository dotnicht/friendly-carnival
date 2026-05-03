use anyhow::{Context, Result};
use std::collections::HashMap;

const BASE_URL: &str = "https://api.coingecko.com/api/v3";

pub struct CoinGeckoClient {
    http: reqwest::Client,
}

impl CoinGeckoClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::new(),
        }
    }

    pub async fn get_price(&self, coingecko_id: &str) -> Result<Option<f64>> {
        let prices = self.get_prices(&[coingecko_id]).await?;
        Ok(prices.get(coingecko_id).copied())
    }

    pub async fn get_prices(&self, ids: &[&str]) -> Result<HashMap<String, f64>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }

        let ids_param = ids.join(",");
        let url = format!("{BASE_URL}/simple/price?ids={ids_param}&vs_currencies=usd");

        let resp: HashMap<String, HashMap<String, f64>> = self
            .http
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .context("CoinGecko request failed")?
            .json()
            .await
            .context("CoinGecko response parse failed")?;

        Ok(resp
            .into_iter()
            .filter_map(|(id, vs)| vs.get("usd").copied().map(|p| (id, p)))
            .collect())
    }
}

impl Default for CoinGeckoClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Maps well-known token symbols to CoinGecko IDs.
pub fn symbol_to_coingecko_id(symbol: &str) -> Option<&'static str> {
    match symbol.to_uppercase().as_str() {
        "ETH" | "WETH" => Some("ethereum"),
        "BTC" | "WBTC" => Some("bitcoin"),
        "SOL" | "WSOL" => Some("solana"),
        "TON" => Some("the-open-network"),
        "USDC" => Some("usd-coin"),
        "USDT" => Some("tether"),
        "DAI" => Some("dai"),
        "BNB" | "WBNB" => Some("binancecoin"),
        "MATIC" | "POL" => Some("matic-network"),
        "AVAX" | "WAVAX" => Some("avalanche-2"),
        "ARB" => Some("arbitrum"),
        "OP" => Some("optimism"),
        "LTC" => Some("litecoin"),
        "DOGE" => Some("dogecoin"),
        "BCH" => Some("bitcoin-cash"),
        _ => None,
    }
}
