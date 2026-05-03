pub mod cache;
pub mod coingecko;

use anyhow::Result;
use std::sync::Arc;

pub use coingecko::CoinGeckoClient;

/// High-level price oracle: tries cache, falls back to CoinGecko.
pub struct PriceOracle {
    client: CoinGeckoClient,
    db: Arc<db::DbPool>,
}

impl PriceOracle {
    pub fn new(db: Arc<db::DbPool>) -> Self {
        Self {
            client: CoinGeckoClient::new(),
            db,
        }
    }

    pub async fn get_price_usd(&self, coingecko_id: &str) -> Result<Option<f64>> {
        if let Some(price) = cache::get_cached_price(&self.db, coingecko_id).await? {
            return Ok(Some(price));
        }
        if let Some(price) = self.client.get_price(coingecko_id).await? {
            cache::store_price(&self.db, coingecko_id, price).await?;
            return Ok(Some(price));
        }
        Ok(None)
    }

    /// Batch lookup: coingecko_ids -> USD prices.
    pub async fn get_prices_usd(&self, ids: &[&str]) -> Result<std::collections::HashMap<String, f64>> {
        self.client.get_prices(ids).await
    }
}
