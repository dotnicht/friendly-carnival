use anyhow::Context;
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::str::FromStr;

pub type DbPool = SqlitePool;

pub async fn init(database_url: &str) -> anyhow::Result<DbPool> {
    let opts = SqliteConnectOptions::from_str(database_url)
        .context("invalid database URL")?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .foreign_keys(true);

    let pool = SqlitePool::connect_with(opts)
        .await
        .context("failed to open SQLite database")?;

    run_migrations(&pool).await?;

    tracing::info!("database ready at {database_url}");
    Ok(pool)
}

async fn run_migrations(pool: &DbPool) -> anyhow::Result<()> {
    sqlx::migrate!("src/migrations")
        .run(pool)
        .await
        .context("database migration failed")?;
    Ok(())
}
