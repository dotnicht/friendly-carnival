use crate::DbPool;
use anyhow::Context;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct WalletRow {
    pub id: String,
    pub name: String,
    pub signer_type: String,
    pub hsm_key_id: Option<String>,
    pub is_master: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct WalletAddressRow {
    pub wallet_id: String,
    pub chain_id: String,
    pub address: String,
    pub derivation_path: Option<String>,
}

pub async fn list_wallets(pool: &DbPool) -> anyhow::Result<Vec<WalletRow>> {
    sqlx::query_as::<_, WalletRow>("SELECT * FROM wallets ORDER BY created_at")
        .fetch_all(pool)
        .await
        .context("list_wallets")
}

pub async fn insert_wallet(pool: &DbPool, w: &WalletRow) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO wallets (id, name, signer_type, hsm_key_id, is_master, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&w.id)
    .bind(&w.name)
    .bind(&w.signer_type)
    .bind(&w.hsm_key_id)
    .bind(w.is_master)
    .bind(w.created_at)
    .execute(pool)
    .await
    .context("insert_wallet")?;
    Ok(())
}

pub async fn delete_wallet(pool: &DbPool, id: &str) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM wallets WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .context("delete_wallet")?;
    Ok(())
}

pub async fn set_master(pool: &DbPool, id: &str) -> anyhow::Result<()> {
    let mut tx = pool.begin().await.context("begin transaction")?;
    sqlx::query("UPDATE wallets SET is_master = 0")
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE wallets SET is_master = 1 WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await.context("set_master commit")?;
    Ok(())
}

pub async fn list_addresses(pool: &DbPool, wallet_id: &str) -> anyhow::Result<Vec<WalletAddressRow>> {
    sqlx::query_as::<_, WalletAddressRow>(
        "SELECT * FROM wallet_addresses WHERE wallet_id = ?",
    )
    .bind(wallet_id)
    .fetch_all(pool)
    .await
    .context("list_addresses")
}

pub async fn insert_address(pool: &DbPool, a: &WalletAddressRow) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO wallet_addresses (wallet_id, chain_id, address, derivation_path)
         VALUES (?, ?, ?, ?)",
    )
    .bind(&a.wallet_id)
    .bind(&a.chain_id)
    .bind(&a.address)
    .bind(&a.derivation_path)
    .execute(pool)
    .await
    .context("insert_address")?;
    Ok(())
}
