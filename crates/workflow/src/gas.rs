use anyhow::Result;
use chain_core::{plugin::PluginRegistry, types::*};
use std::sync::Arc;

/// Minimum native token reserve a wallet must have to pay for one standard tx.
/// This is per-chain; units are in wei (or lamports, satoshis, etc.).
pub const GAS_RESERVE_MULTIPLIER: u64 = 3; // 3x estimated gas for safety margin

pub struct GasEstimator {
    registry: Arc<PluginRegistry>,
}

impl GasEstimator {
    pub fn new(registry: Arc<PluginRegistry>) -> Self {
        Self { registry }
    }

    /// Check if `address` on `chain_id` has enough native balance to pay for `num_txs` transactions.
    /// Returns the shortfall in raw units if insufficient, or 0 if sufficient.
    pub async fn shortfall(
        &self,
        chain_id: &ChainId,
        address: &Address,
        num_txs: u64,
    ) -> Result<u128> {
        let plugin = self
            .registry
            .get(chain_id)
            .ok_or_else(|| anyhow::anyhow!("no plugin for chain {chain_id}"))?;

        let native_balance = plugin.get_native_balance(address).await?;
        let balance: u128 = native_balance.raw_amount.parse().unwrap_or(0);

        // Estimate gas for a simple transfer as a proxy.
        let dummy_tx = TxRequest {
            chain_id: chain_id.clone(),
            from: address.clone(),
            to: address.clone(),
            token: TokenAddress::native(),
            amount_raw: "0".into(),
            data: None,
        };
        let estimate = plugin.estimate_gas(&dummy_tx).await?;
        let fee_per_tx: u128 = estimate.total_fee_raw.parse().unwrap_or(0);
        let needed = fee_per_tx * GAS_RESERVE_MULTIPLIER as u128 * num_txs as u128;

        if balance >= needed {
            Ok(0)
        } else {
            Ok(needed - balance)
        }
    }
}
