use crate::DbPool;
use anyhow::Context;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct BalanceCacheRow {
    pub wallet_id: String,
    pub chain_id: String,
    pub token_address: String,
    pub amount: String,
    pub usd_value: Option<f64>,
    pub updated_at: i64,
}

pub async fn upsert_balance(pool: &DbPool, row: &BalanceCacheRow) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO balance_cache
         (wallet_id, chain_id, token_address, amount, usd_value, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&row.wallet_id)
    .bind(&row.chain_id)
    .bind(&row.token_address)
    .bind(&row.amount)
    .bind(row.usd_value)
    .bind(row.updated_at)
    .execute(pool)
    .await
    .context("upsert_balance")?;
    Ok(())
}

pub async fn get_balances_for_wallet(
    pool: &DbPool,
    wallet_id: &str,
) -> anyhow::Result<Vec<BalanceCacheRow>> {
    sqlx::query_as::<_, BalanceCacheRow>(
        "SELECT * FROM balance_cache WHERE wallet_id = ?",
    )
    .bind(wallet_id)
    .fetch_all(pool)
    .await
    .context("get_balances_for_wallet")
}

pub async fn get_price(pool: &DbPool, coingecko_id: &str) -> anyhow::Result<Option<f64>> {
    let row: Option<(f64,)> =
        sqlx::query_as("SELECT usd_price FROM price_cache WHERE coingecko_id = ?")
            .bind(coingecko_id)
            .fetch_optional(pool)
            .await
            .context("get_price")?;
    Ok(row.map(|(p,)| p))
}

pub async fn upsert_price(
    pool: &DbPool,
    coingecko_id: &str,
    usd_price: f64,
    updated_at: i64,
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO price_cache (coingecko_id, usd_price, updated_at)
         VALUES (?, ?, ?)",
    )
    .bind(coingecko_id)
    .bind(usd_price)
    .bind(updated_at)
    .execute(pool)
    .await
    .context("upsert_price")?;
    Ok(())
}
