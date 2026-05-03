use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    error::ChainResult,
    types::{
        Address, ChainId, GasEstimate, SignedTx, TokenAddress, TokenBalance, TxHash, TxReceipt,
        TxRequest, UnsignedTx,
    },
};

#[async_trait]
pub trait ChainPlugin: Send + Sync {
    fn chain_id(&self) -> &ChainId;
    fn display_name(&self) -> &str;

    /// Native token balance (ETH, SOL, BTC, TON, etc.)
    async fn get_native_balance(&self, address: &Address) -> ChainResult<TokenBalance>;

    /// Balances for a specific list of token contract addresses.
    async fn get_token_balances(
        &self,
        address: &Address,
        tokens: &[TokenAddress],
    ) -> ChainResult<Vec<TokenBalance>>;

    /// Discover all tokens with non-zero balances (uses indexer API or event scanning).
    async fn discover_token_balances(&self, address: &Address) -> ChainResult<Vec<TokenBalance>>;

    async fn estimate_gas(&self, tx: &TxRequest) -> ChainResult<GasEstimate>;
    async fn build_transaction(&self, tx: &TxRequest) -> ChainResult<UnsignedTx>;
    async fn broadcast_transaction(&self, signed_tx: &SignedTx) -> ChainResult<TxHash>;
    async fn wait_for_confirmation(
        &self,
        tx_hash: &TxHash,
        confirmations: u32,
    ) -> ChainResult<TxReceipt>;

    async fn is_connected(&self) -> bool;
}

/// Registry of all loaded chain plugins, keyed by ChainId.
#[derive(Default)]
pub struct PluginRegistry {
    plugins: HashMap<ChainId, Arc<dyn ChainPlugin>>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, plugin: Arc<dyn ChainPlugin>) {
        self.plugins.insert(plugin.chain_id().clone(), plugin);
    }

    pub fn get(&self, chain_id: &ChainId) -> Option<Arc<dyn ChainPlugin>> {
        self.plugins.get(chain_id).cloned()
    }

    pub fn all(&self) -> impl Iterator<Item = (&ChainId, &Arc<dyn ChainPlugin>)> {
        self.plugins.iter()
    }

    pub fn chain_ids(&self) -> Vec<ChainId> {
        self.plugins.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}
