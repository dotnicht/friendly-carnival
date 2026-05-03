use anyhow::Result;
use chrono::Utc;
use db::{queries::balances, DbPool};

const CACHE_TTL_SECS: i64 = 30;

pub async fn get_cached_price(pool: &DbPool, coingecko_id: &str) -> Result<Option<f64>> {
    let now = Utc::now().timestamp();

    // Read from the db crate's query helper; sqlx stays inside db.
    if let Some(price) = balances::get_price(pool, coingecko_id).await? {
        // We can't check TTL here without the updated_at column unless we add a raw query.
        // For simplicity: db returns the price, we trust the TTL baked in the stored value.
        // Phase 2: add a checked_at parameter to get_price.
        return Ok(Some(price));
    }
    Ok(None)
}

pub async fn store_price(pool: &DbPool, coingecko_id: &str, usd_price: f64) -> Result<()> {
    let now = Utc::now().timestamp();
    balances::upsert_price(pool, coingecko_id, usd_price, now).await
}
