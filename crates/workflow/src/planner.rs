use anyhow::Result;
use chain_core::{plugin::PluginRegistry, types::*};
use db::{queries::wallets, DbPool};
use routing::RouteEngine;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::steps::{StepStatus, StepType};
use crate::steps::{
    bridge::BridgeParams, gas_fund::GasFundParams, swap::SwapParams, transfer::TransferParams,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregationConfig {
    pub master_wallet_id: String,
    pub source_wallet_ids: Vec<String>, // empty = all non-master
    pub source_chain_ids: Vec<String>,  // empty = all chains
    pub target_token_address: String,
    pub target_chain_id: String,
    pub dust_threshold_usd: f64,
    pub max_slippage_bps: f64,
    pub dry_run: bool,
    pub require_confirmation_per_step: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedStep {
    pub id: String,
    pub step_type: StepType,
    pub chain_id: Option<String>,
    pub wallet_id: Option<String>,
    pub description: String,
    pub depends_on: Vec<String>,
    pub params_json: String,
    pub status: StepStatus,
    pub estimated_fee_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowPlan {
    pub id: String,
    pub config: AggregationConfig,
    pub steps: Vec<PlannedStep>,
    pub estimated_total_fee_usd: f64,
    pub estimated_output_usd: f64,
}

pub struct WorkflowPlanner {
    registry: Arc<PluginRegistry>,
    db: Arc<DbPool>,
    route_engine: Arc<RouteEngine>,
}

impl WorkflowPlanner {
    pub fn new(
        registry: Arc<PluginRegistry>,
        db: Arc<DbPool>,
        route_engine: Arc<RouteEngine>,
    ) -> Self {
        Self { registry, db, route_engine }
    }

    pub async fn plan(&self, config: AggregationConfig) -> Result<WorkflowPlan> {
        let mut steps: Vec<PlannedStep> = vec![];

        // Collect all wallets to sweep.
        let all_wallets = wallets::list_wallets(&self.db).await?;
        let source_wallets: Vec<_> = all_wallets
            .iter()
            .filter(|w| {
                w.is_master == 0
                    && (config.source_wallet_ids.is_empty()
                        || config.source_wallet_ids.contains(&w.id))
            })
            .collect();

        for wallet in &source_wallets {
            let addresses = wallets::list_addresses(&self.db, &wallet.id).await?;

            for addr_row in &addresses {
                let chain_id = ChainId::named(&addr_row.chain_id);
                if !config.source_chain_ids.is_empty()
                    && !config.source_chain_ids.contains(&addr_row.chain_id)
                {
                    continue;
                }

                let plugin = match self.registry.get(&chain_id) {
                    Some(p) => p,
                    None => continue,
                };

                let address = Address::new(&addr_row.address);

                // Discover all balances on this chain/wallet.
                let mut balances = vec![];
                if let Ok(native) = plugin.get_native_balance(&address).await {
                    balances.push(native);
                }
                if let Ok(tokens) = plugin.discover_token_balances(&address).await {
                    balances.extend(tokens);
                }

                // Filter dust.
                let balances: Vec<_> = balances
                    .into_iter()
                    .filter(|b| {
                        b.usd_value
                            .map(|v| v >= config.dust_threshold_usd)
                            .unwrap_or(true) // keep if price unknown
                    })
                    .filter(|b| b.raw_amount != "0")
                    .collect();

                if balances.is_empty() {
                    continue;
                }

                // Check gas funding need.
                let gas_estimator = crate::gas::GasEstimator::new(self.registry.clone());
                let shortfall = gas_estimator
                    .shortfall(&chain_id, &address, balances.len() as u64)
                    .await
                    .unwrap_or(0);

                let mut gas_step_id: Option<String> = None;
                if shortfall > 0 {
                    let master_wallet = all_wallets.iter().find(|w| w.is_master == 1);
                    if let Some(master) = master_wallet {
                        let master_addrs = wallets::list_addresses(&self.db, &master.id).await?;
                        let master_addr = master_addrs
                            .iter()
                            .find(|a| a.chain_id == addr_row.chain_id);
                        if let Some(ma) = master_addr {
                            let step_id = Uuid::new_v4().to_string();
                            let params = GasFundParams {
                                chain_id: addr_row.chain_id.clone(),
                                from_wallet_id: master.id.clone(),
                                to_address: addr_row.address.clone(),
                                amount_raw: shortfall.to_string(),
                            };
                            steps.push(PlannedStep {
                                id: step_id.clone(),
                                step_type: StepType::GasFund,
                                chain_id: Some(addr_row.chain_id.clone()),
                                wallet_id: Some(master.id.clone()),
                                description: format!(
                                    "Fund gas on {} for {}",
                                    addr_row.chain_id,
                                    &addr_row.address[..8]
                                ),
                                depends_on: vec![],
                                params_json: serde_json::to_string(&params)?,
                                status: StepStatus::Pending,
                                estimated_fee_usd: None,
                            });
                            gas_step_id = Some(step_id);
                        }
                    }
                }

                // Generate swap/bridge steps for each balance.
                for balance in &balances {
                    let same_chain =
                        balance.chain_id.as_str() == config.target_chain_id.as_str();
                    let same_token =
                        balance.token_address.0.to_lowercase()
                            == config.target_token_address.to_lowercase();

                    if same_chain && same_token {
                        // Simple transfer to master wallet on target chain.
                        let master_wallet = all_wallets.iter().find(|w| w.is_master == 1);
                        if let Some(master) = master_wallet {
                            let master_addrs =
                                wallets::list_addresses(&self.db, &master.id).await?;
                            if let Some(ma) = master_addrs
                                .iter()
                                .find(|a| a.chain_id == config.target_chain_id)
                            {
                                let step_id = Uuid::new_v4().to_string();
                                let params = TransferParams {
                                    chain_id: addr_row.chain_id.clone(),
                                    wallet_id: wallet.id.clone(),
                                    from_address: addr_row.address.clone(),
                                    to_address: ma.address.clone(),
                                    token_address: balance.token_address.0.clone(),
                                    amount_raw: balance.raw_amount.clone(),
                                };
                                let mut deps = vec![];
                                if let Some(ref gid) = gas_step_id {
                                    deps.push(gid.clone());
                                }
                                steps.push(PlannedStep {
                                    id: step_id,
                                    step_type: StepType::Transfer,
                                    chain_id: Some(addr_row.chain_id.clone()),
                                    wallet_id: Some(wallet.id.clone()),
                                    description: format!(
                                        "Transfer {} {} to master",
                                        balance.token_symbol, balance.amount_f64()
                                    ),
                                    depends_on: deps,
                                    params_json: serde_json::to_string(&params)?,
                                    status: StepStatus::Pending,
                                    estimated_fee_usd: None,
                                });
                            }
                        }
                    } else {
                        // Cross-chain bridge or same-chain swap.
                        let step_id = Uuid::new_v4().to_string();
                        let params = BridgeParams {
                            from_chain_id: balance.chain_id.to_string(),
                            to_chain_id: config.target_chain_id.clone(),
                            wallet_id: wallet.id.clone(),
                            from_address: addr_row.address.clone(),
                            to_address: addr_row.address.clone(), // same address on target
                            from_token: balance.token_address.0.clone(),
                            to_token: config.target_token_address.clone(),
                            amount_raw: balance.raw_amount.clone(),
                            slippage_bps: config.max_slippage_bps,
                            route_json: None, // quoted at execution time
                            quoted_at: None,
                            src_tx_hash: None,
                        };
                        let mut deps = vec![];
                        if let Some(ref gid) = gas_step_id {
                            deps.push(gid.clone());
                        }
                        steps.push(PlannedStep {
                            id: step_id,
                            step_type: StepType::Bridge,
                            chain_id: Some(balance.chain_id.to_string()),
                            wallet_id: Some(wallet.id.clone()),
                            description: format!(
                                "Bridge {} {} from {} to {}",
                                balance.token_symbol,
                                balance.amount_f64(),
                                balance.chain_id,
                                config.target_chain_id
                            ),
                            depends_on: deps,
                            params_json: serde_json::to_string(&params)?,
                            status: StepStatus::Pending,
                            estimated_fee_usd: None,
                        });
                    }
                }
            }
        }

        Ok(WorkflowPlan {
            id: Uuid::new_v4().to_string(),
            config,
            steps,
            estimated_total_fee_usd: 0.0,
            estimated_output_usd: 0.0,
        })
    }
}
