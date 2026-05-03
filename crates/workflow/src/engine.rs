use anyhow::Result;
use chrono::Utc;
use db::{queries::workflows, DbPool};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use tracing::{error, info};
use uuid::Uuid;

use crate::planner::{PlannedStep, WorkflowPlan};
use crate::steps::StepStatus;

#[derive(Debug, Clone)]
pub struct StepEvent {
    pub run_id: String,
    pub step_id: String,
    pub status: StepStatus,
    pub result_json: Option<String>,
    pub error: Option<String>,
}

pub struct WorkflowEngine {
    db: Arc<DbPool>,
    paused: Arc<Mutex<HashSet<String>>>,
    /// Broadcast channel for streaming step updates to gRPC subscribers.
    event_tx: broadcast::Sender<StepEvent>,
}

impl WorkflowEngine {
    pub fn new(db: Arc<DbPool>) -> Self {
        let (event_tx, _) = broadcast::channel(256);
        Self {
            db,
            paused: Arc::new(Mutex::new(HashSet::new())),
            event_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<StepEvent> {
        self.event_tx.subscribe()
    }

    pub async fn start(&self, plan: WorkflowPlan) -> Result<String> {
        let run_id = Uuid::new_v4().to_string();
        let config_json = serde_json::to_string(&plan.config)?;

        // Persist run.
        workflows::insert_run(
            &self.db,
            &workflows::WorkflowRunRow {
                id: run_id.clone(),
                config_json,
                status: "running".into(),
                created_at: Utc::now().timestamp(),
                completed_at: None,
            },
        )
        .await?;

        // Persist all steps.
        for (i, step) in plan.steps.iter().enumerate() {
            workflows::insert_step(
                &self.db,
                &workflows::WorkflowStepRow {
                    id: step.id.clone(),
                    run_id: run_id.clone(),
                    r#type: step.step_type.to_string(),
                    chain_id: step.chain_id.clone(),
                    wallet_id: step.wallet_id.clone(),
                    status: "pending".into(),
                    params_json: step.params_json.clone(),
                    result_json: None,
                    depends_on_json: Some(serde_json::to_string(&step.depends_on)?),
                    sequence_order: i as i64,
                },
            )
            .await?;
        }

        // Run the DAG executor in a background task.
        let run_id_clone = run_id.clone();
        let db = self.db.clone();
        let paused = self.paused.clone();
        let event_tx = self.event_tx.clone();
        let steps = plan.steps.clone();
        let dry_run = plan.config.dry_run;

        tokio::spawn(async move {
            if let Err(e) =
                run_dag(run_id_clone.clone(), steps, db.clone(), paused, event_tx, dry_run).await
            {
                error!(run_id = %run_id_clone, "workflow failed: {e}");
                let _ = workflows::update_run_status(
                    &db,
                    &run_id_clone,
                    "failed",
                    Some(Utc::now().timestamp()),
                )
                .await;
            }
        });

        Ok(run_id)
    }

    pub async fn pause(&self, run_id: &str) {
        self.paused.lock().await.insert(run_id.to_owned());
    }

    pub async fn resume(&self, run_id: &str) {
        self.paused.lock().await.remove(run_id);
    }

    pub async fn cancel(&self, run_id: &str) -> Result<()> {
        self.pause(run_id).await;
        workflows::update_run_status(
            &self.db,
            run_id,
            "cancelled",
            Some(Utc::now().timestamp()),
        )
        .await?;
        Ok(())
    }
}

async fn run_dag(
    run_id: String,
    steps: Vec<PlannedStep>,
    db: Arc<DbPool>,
    paused: Arc<Mutex<HashSet<String>>>,
    event_tx: broadcast::Sender<StepEvent>,
    dry_run: bool,
) -> Result<()> {
    // Build dependency map: step_id -> set of dependency IDs.
    let step_map: HashMap<String, PlannedStep> = steps
        .iter()
        .map(|s| (s.id.clone(), s.clone()))
        .collect();

    let mut status_map: HashMap<String, StepStatus> = steps
        .iter()
        .map(|s| (s.id.clone(), StepStatus::Pending))
        .collect();

    // Max concurrent steps executing at once.
    let semaphore = Arc::new(tokio::sync::Semaphore::new(3));
    let mut join_handles = vec![];

    loop {
        // Check pause.
        if paused.lock().await.contains(&run_id) {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            continue;
        }

        // Find steps that are ready (all deps done, currently pending).
        let ready: Vec<String> = status_map
            .iter()
            .filter(|(_, s)| **s == StepStatus::Pending)
            .filter(|(id, _)| {
                let step = &step_map[*id];
                step.depends_on
                    .iter()
                    .all(|dep| status_map.get(dep).map(|s| *s == StepStatus::Done).unwrap_or(false))
            })
            .map(|(id, _)| id.clone())
            .collect();

        for step_id in ready {
            status_map.insert(step_id.clone(), StepStatus::Ready);

            let permit = semaphore.clone().acquire_owned().await?;
            let step = step_map[&step_id].clone();
            let db_c = db.clone();
            let run_id_c = run_id.clone();
            let event_tx_c = event_tx.clone();
            let status_map_ref = Arc::new(Mutex::new(()));

            let handle = tokio::spawn(async move {
                let _permit = permit;
                execute_step(&run_id_c, &step, &db_c, &event_tx_c, dry_run).await
            });
            join_handles.push((step_id, handle));
        }

        // Collect finished handles.
        let mut remaining = vec![];
        for (step_id, handle) in join_handles.drain(..) {
            if handle.is_finished() {
                match handle.await {
                    Ok(Ok(result_status)) => {
                        status_map.insert(step_id.clone(), result_status.clone());
                        // If a step failed, mark its transitive dependents as Skipped.
                        if result_status == StepStatus::Failed {
                            propagate_skip(&step_id, &step_map, &mut status_map, &db, &event_tx).await;
                        }
                    }
                    Ok(Err(e)) => {
                        error!(step_id = %step_id, "step error: {e}");
                        status_map.insert(step_id.clone(), StepStatus::Failed);
                        propagate_skip(&step_id, &step_map, &mut status_map, &db, &event_tx).await;
                    }
                    Err(e) => {
                        error!(step_id = %step_id, "step panic: {e}");
                        status_map.insert(step_id, StepStatus::Failed);
                    }
                }
            } else {
                remaining.push((step_id, handle));
            }
        }
        join_handles = remaining;

        // Check if all steps are terminal.
        let all_done = status_map.values().all(|s| {
            matches!(
                s,
                StepStatus::Done | StepStatus::Failed | StepStatus::Skipped
            )
        });

        if all_done && join_handles.is_empty() {
            break;
        }

        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    let final_status = if status_map.values().any(|s| *s == StepStatus::Failed) {
        "failed"
    } else {
        "done"
    };
    workflows::update_run_status(&db, &run_id, final_status, Some(Utc::now().timestamp())).await?;
    info!(run_id = %run_id, status = %final_status, "workflow complete");

    Ok(())
}

async fn execute_step(
    run_id: &str,
    step: &PlannedStep,
    db: &DbPool,
    event_tx: &broadcast::Sender<StepEvent>,
    dry_run: bool,
) -> Result<StepStatus> {
    info!(
        run_id = %run_id,
        step_id = %step.id,
        step_type = %step.step_type,
        "executing step"
    );

    let _ = workflows::update_step_status(db, &step.id, "signing", None).await;
    let _ = event_tx.send(StepEvent {
        run_id: run_id.to_owned(),
        step_id: step.id.clone(),
        status: StepStatus::Signing,
        result_json: None,
        error: None,
    });

    if dry_run {
        // Simulate success without broadcasting.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let _ = workflows::update_step_status(db, &step.id, "done", Some("{\"dry_run\":true}")).await;
        let _ = event_tx.send(StepEvent {
            run_id: run_id.to_owned(),
            step_id: step.id.clone(),
            status: StepStatus::Done,
            result_json: Some("{\"dry_run\":true}".into()),
            error: None,
        });
        return Ok(StepStatus::Done);
    }

    // TODO: real execution dispatches to signing + chain plugin based on step_type.
    // This is the Phase 2 implementation. For now, return Pending as a placeholder.
    Err(anyhow::anyhow!(
        "step execution not yet implemented for type {:?}",
        step.step_type
    ))
}

async fn propagate_skip(
    failed_id: &str,
    step_map: &HashMap<String, PlannedStep>,
    status_map: &mut HashMap<String, StepStatus>,
    db: &DbPool,
    event_tx: &broadcast::Sender<StepEvent>,
) {
    for (id, step) in step_map {
        if step.depends_on.contains(&failed_id.to_owned())
            && status_map.get(id).map(|s| *s == StepStatus::Pending).unwrap_or(false)
        {
            status_map.insert(id.clone(), StepStatus::Skipped);
            let _ = workflows::update_step_status(db, id, "skipped", None).await;
            let _ = event_tx.send(StepEvent {
                run_id: String::new(),
                step_id: id.clone(),
                status: StepStatus::Skipped,
                result_json: None,
                error: Some(format!("skipped because {failed_id} failed")),
            });
        }
    }
}
