mod config;

use anyhow::Context;
use chain_core::plugin::PluginRegistry;
use grpc_handlers::{
    balance_service::BalanceServiceImpl, cex_service::CexServiceImpl,
    wallet_service::WalletServiceImpl, workflow_service::WorkflowServiceImpl,
};
use plugin_evm::{adapter::EvmAdapter, chain_configs::default_chains};
use plugin_bitcoin::{adapter::BitcoinAdapter, fork_configs::default_forks};
use plugin_solana::adapter::SolanaAdapter;
use plugin_ton::adapter::TonAdapter;
use pricing::PriceOracle;
use proto_gen::{
    balance::balance_service_server::BalanceServiceServer,
    cex::cex_service_server::CexServiceServer,
    wallet::wallet_service_server::WalletServiceServer,
    workflow::workflow_service_server::WorkflowServiceServer,
};
use routing::RouteEngine;
use std::sync::Arc;
use tonic::transport::Server;
use tracing::info;
use workflow::{engine::WorkflowEngine, planner::WorkflowPlanner};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("crypto_panel=info".parse()?)
                .add_directive("info".parse()?),
        )
        .init();

    let cfg = config::Config::from_env();
    info!("starting crypto-panel gRPC server on {}", cfg.grpc_addr);

    // Database.
    let db_pool = db::pool::init(&cfg.database_url)
        .await
        .context("database init")?;
    let db = Arc::new(db_pool);

    // Plugin registry.
    let mut registry = PluginRegistry::new();

    // Register EVM chains.
    for chain_cfg in default_chains() {
        match EvmAdapter::new(chain_cfg.clone()) {
            Ok(adapter) => {
                info!(chain = %chain_cfg.name, "registered EVM chain plugin");
                registry.register(Arc::new(adapter));
            }
            Err(e) => {
                tracing::warn!(chain = %chain_cfg.name, "failed to init EVM adapter: {e}");
            }
        }
    }

    // Register Bitcoin forks.
    for fork_cfg in default_forks() {
        info!(chain = %fork_cfg.name, "registered Bitcoin fork plugin");
        registry.register(Arc::new(BitcoinAdapter::new(fork_cfg)));
    }

    // Register Solana.
    let sol_rpc = std::env::var("SOL_RPC_URL")
        .unwrap_or_else(|_| "https://api.mainnet-beta.solana.com".into());
    registry.register(Arc::new(SolanaAdapter::new(sol_rpc)));
    info!("registered Solana plugin");

    // Register TON.
    registry.register(Arc::new(TonAdapter::new()));
    info!("registered TON plugin");

    info!(
        "plugin registry: {} chains loaded",
        registry.len()
    );

    let registry = Arc::new(registry);

    // Pricing oracle.
    let pricing = Arc::new(PriceOracle::new(db.clone()));

    // Routing engine.
    let route_engine = Arc::new(RouteEngine::new());

    // Workflow engine + planner.
    let workflow_engine = Arc::new(WorkflowEngine::new(db.clone()));
    let workflow_planner = Arc::new(WorkflowPlanner::new(
        registry.clone(),
        db.clone(),
        route_engine,
    ));

    // Build gRPC services.
    let wallet_svc = WalletServiceServer::new(WalletServiceImpl::new(db.clone()));
    let balance_svc = BalanceServiceServer::new(BalanceServiceImpl::new(
        registry.clone(),
        db.clone(),
        pricing,
    ));
    let workflow_svc = WorkflowServiceServer::new(WorkflowServiceImpl::new(
        workflow_planner,
        workflow_engine,
    ));
    let cex_svc = CexServiceServer::new(CexServiceImpl);

    let addr = cfg.grpc_addr.parse().context("invalid GRPC_ADDR")?;

    info!("gRPC server listening on {addr}");

    Server::builder()
        .add_service(wallet_svc)
        .add_service(balance_svc)
        .add_service(workflow_svc)
        .add_service(cex_svc)
        .serve(addr)
        .await
        .context("gRPC server error")?;

    Ok(())
}
