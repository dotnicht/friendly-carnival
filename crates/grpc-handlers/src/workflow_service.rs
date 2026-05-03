use proto_gen::workflow::{
    workflow_service_server::WorkflowService, AggregationConfig as ProtoConfig, ListWorkflowRunsRequest,
    ListWorkflowRunsResponse, StartWorkflowRequest, WorkflowEvent, WorkflowIdRequest,
    WorkflowPlan as ProtoWorkflowPlan, WorkflowStatus, WorkflowStatusResponse,
};
use std::sync::Arc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::{Request, Response, Status};
use workflow::{planner::AggregationConfig, WorkflowEngine, WorkflowPlanner};

pub struct WorkflowServiceImpl {
    planner: Arc<WorkflowPlanner>,
    engine: Arc<WorkflowEngine>,
}

impl WorkflowServiceImpl {
    pub fn new(planner: Arc<WorkflowPlanner>, engine: Arc<WorkflowEngine>) -> Self {
        Self { planner, engine }
    }
}

#[tonic::async_trait]
impl WorkflowService for WorkflowServiceImpl {
    type StartWorkflowStream = ReceiverStream<Result<WorkflowEvent, Status>>;

    async fn plan_aggregation(
        &self,
        req: Request<ProtoConfig>,
    ) -> Result<Response<ProtoWorkflowPlan>, Status> {
        let r = req.into_inner();
        let config = AggregationConfig {
            master_wallet_id: r.master_wallet_id,
            source_wallet_ids: r.source_wallet_ids,
            source_chain_ids: r.source_chain_ids,
            target_token_address: r.target_token_address,
            target_chain_id: r.target_chain_id,
            dust_threshold_usd: r.dust_threshold_usd,
            max_slippage_bps: r.max_slippage_bps,
            dry_run: r.dry_run,
            require_confirmation_per_step: r.require_confirmation_per_step,
        };

        let plan = self
            .planner
            .plan(config)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        // Store plan ID for StartWorkflow to reference.
        // For now encode plan directly in the response; Phase 2 will cache it.
        let plan_json = serde_json::to_string(&plan)
            .map_err(|e| Status::internal(e.to_string()))?;

        Ok(Response::new(ProtoWorkflowPlan {
            plan_id: plan.id,
            steps: vec![], // TODO: convert PlannedStep → proto WorkflowStep
            estimated_total_fee_usd: format!("{:.2}", plan.estimated_total_fee_usd),
            estimated_output_usd: format!("{:.2}", plan.estimated_output_usd),
            total_step_count: plan.steps.len() as i32,
        }))
    }

    async fn start_workflow(
        &self,
        _req: Request<StartWorkflowRequest>,
    ) -> Result<Response<Self::StartWorkflowStream>, Status> {
        Err(Status::unimplemented("StartWorkflow requires plan cache — Phase 2"))
    }

    async fn pause_workflow(
        &self,
        req: Request<WorkflowIdRequest>,
    ) -> Result<Response<WorkflowStatusResponse>, Status> {
        let id = req.into_inner().id;
        self.engine.pause(&id).await;
        Ok(Response::new(WorkflowStatusResponse {
            id,
            status: "paused".into(),
        }))
    }

    async fn resume_workflow(
        &self,
        req: Request<WorkflowIdRequest>,
    ) -> Result<Response<WorkflowStatusResponse>, Status> {
        let id = req.into_inner().id;
        self.engine.resume(&id).await;
        Ok(Response::new(WorkflowStatusResponse {
            id,
            status: "running".into(),
        }))
    }

    async fn cancel_workflow(
        &self,
        req: Request<WorkflowIdRequest>,
    ) -> Result<Response<WorkflowStatusResponse>, Status> {
        let id = req.into_inner().id;
        self.engine
            .cancel(&id)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(WorkflowStatusResponse {
            id,
            status: "cancelled".into(),
        }))
    }

    async fn get_workflow_status(
        &self,
        req: Request<WorkflowIdRequest>,
    ) -> Result<Response<WorkflowStatus>, Status> {
        let id = req.into_inner().id;
        let run = db::queries::workflows::get_run(
            // We don't have direct db access here — needs injection in Phase 2.
            // Placeholder:
            todo!(),
            &id,
        )
        .await
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::not_found("workflow not found"))?;

        Ok(Response::new(WorkflowStatus {
            id: run.id,
            status: run.status,
            steps: vec![],
            created_at: run.created_at,
            completed_at: run.completed_at.unwrap_or(0),
        }))
    }

    async fn list_workflow_runs(
        &self,
        _req: Request<ListWorkflowRunsRequest>,
    ) -> Result<Response<ListWorkflowRunsResponse>, Status> {
        Ok(Response::new(ListWorkflowRunsResponse { runs: vec![] }))
    }
}
