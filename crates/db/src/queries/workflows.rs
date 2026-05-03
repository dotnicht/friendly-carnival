use crate::DbPool;
use anyhow::Context;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct WorkflowRunRow {
    pub id: String,
    pub config_json: String,
    pub status: String,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct WorkflowStepRow {
    pub id: String,
    pub run_id: String,
    pub r#type: String,
    pub chain_id: Option<String>,
    pub wallet_id: Option<String>,
    pub status: String,
    pub params_json: String,
    pub result_json: Option<String>,
    pub depends_on_json: Option<String>,
    pub sequence_order: i64,
}

pub async fn insert_run(pool: &DbPool, row: &WorkflowRunRow) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO workflow_runs (id, config_json, status, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(&row.id)
    .bind(&row.config_json)
    .bind(&row.status)
    .bind(row.created_at)
    .execute(pool)
    .await
    .context("insert_run")?;
    Ok(())
}

pub async fn update_run_status(
    pool: &DbPool,
    id: &str,
    status: &str,
    completed_at: Option<i64>,
) -> anyhow::Result<()> {
    sqlx::query(
        "UPDATE workflow_runs SET status = ?, completed_at = ? WHERE id = ?",
    )
    .bind(status)
    .bind(completed_at)
    .bind(id)
    .execute(pool)
    .await
    .context("update_run_status")?;
    Ok(())
}

pub async fn get_run(pool: &DbPool, id: &str) -> anyhow::Result<Option<WorkflowRunRow>> {
    sqlx::query_as::<_, WorkflowRunRow>("SELECT * FROM workflow_runs WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .context("get_run")
}

pub async fn list_runs(pool: &DbPool, limit: i64, offset: i64) -> anyhow::Result<Vec<WorkflowRunRow>> {
    sqlx::query_as::<_, WorkflowRunRow>(
        "SELECT * FROM workflow_runs ORDER BY created_at DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .context("list_runs")
}

pub async fn insert_step(pool: &DbPool, row: &WorkflowStepRow) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO workflow_steps
         (id, run_id, type, chain_id, wallet_id, status, params_json, result_json, depends_on_json, sequence_order)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&row.id)
    .bind(&row.run_id)
    .bind(&row.r#type)
    .bind(&row.chain_id)
    .bind(&row.wallet_id)
    .bind(&row.status)
    .bind(&row.params_json)
    .bind(&row.result_json)
    .bind(&row.depends_on_json)
    .bind(row.sequence_order)
    .execute(pool)
    .await
    .context("insert_step")?;
    Ok(())
}

pub async fn update_step_status(
    pool: &DbPool,
    id: &str,
    status: &str,
    result_json: Option<&str>,
) -> anyhow::Result<()> {
    sqlx::query("UPDATE workflow_steps SET status = ?, result_json = ? WHERE id = ?")
        .bind(status)
        .bind(result_json)
        .bind(id)
        .execute(pool)
        .await
        .context("update_step_status")?;
    Ok(())
}

pub async fn list_steps_for_run(
    pool: &DbPool,
    run_id: &str,
) -> anyhow::Result<Vec<WorkflowStepRow>> {
    sqlx::query_as::<_, WorkflowStepRow>(
        "SELECT * FROM workflow_steps WHERE run_id = ? ORDER BY sequence_order",
    )
    .bind(run_id)
    .fetch_all(pool)
    .await
    .context("list_steps_for_run")
}
