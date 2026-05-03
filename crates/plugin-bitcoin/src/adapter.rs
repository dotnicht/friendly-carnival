use async_trait::async_trait;
use chain_core::{
    error::{ChainError, ChainResult},
    plugin::ChainPlugin,
    types::*,
};

use crate::fork_configs::BitcoinForkConfig;

pub struct BitcoinAdapter {
    config: BitcoinForkConfig,
    http: reqwest::Client,
}

impl BitcoinAdapter {
    pub fn new(config: BitcoinForkConfig) -> Self {
        Self {
            config,
            http: reqwest::Client::new(),
        }
    }

    /// Query balance from Electrum via its JSON-RPC HTTP interface,
    /// or fall back to a block explorer REST API.
    async fn query_balance_satoshis(&self, address: &str) -> ChainResult<u64> {
        // Use a public block explorer API as a stopgap.
        // Production: replace with direct Electrum TCP/SSL connection.
        let url = format!(
            "https://blockstream.info/api/address/{address}"
        );
        let resp: serde_json::Value = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?
            .json()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        let funded = resp["chain_stats"]["funded_txo_sum"].as_u64().unwrap_or(0);
        let spent = resp["chain_stats"]["spent_txo_sum"].as_u64().unwrap_or(0);
        Ok(funded.saturating_sub(spent))
    }
}

#[async_trait]
impl ChainPlugin for BitcoinAdapter {
    fn chain_id(&self) -> &ChainId {
        &self.config.chain_id
    }

    fn display_name(&self) -> &str {
        self.config.name
    }

    async fn get_native_balance(&self, address: &Address) -> ChainResult<TokenBalance> {
        let sats = self.query_balance_satoshis(&address.0).await?;
        Ok(TokenBalance {
            chain_id: self.config.chain_id.clone(),
            token_address: TokenAddress::native(),
            token_symbol: self.config.ticker.to_owned(),
            token_decimals: self.config.decimals,
            raw_amount: sats.to_string(),
            usd_value: None,
        })
    }

    async fn get_token_balances(
        &self,
        _address: &Address,
        _tokens: &[TokenAddress],
    ) -> ChainResult<Vec<TokenBalance>> {
        // Bitcoin UTXO chains have no token contracts.
        Ok(vec![])
    }

    async fn discover_token_balances(&self, _address: &Address) -> ChainResult<Vec<TokenBalance>> {
        Ok(vec![])
    }

    async fn estimate_gas(&self, _tx: &TxRequest) -> ChainResult<GasEstimate> {
        // Simplified: sat/vbyte fee estimation via block explorer.
        Ok(GasEstimate {
            units: 250, // typical P2WPKH vbytes
            unit_price_raw: "10".into(), // sat/vbyte placeholder
            total_fee_raw: "2500".into(),
            total_fee_usd: None,
        })
    }

    async fn build_transaction(&self, _tx: &TxRequest) -> ChainResult<UnsignedTx> {
        Err(ChainError::Unsupported {
            chain_id: self.config.chain_id.to_string(),
            reason: "Bitcoin tx building requires UTXO selection — not yet implemented".into(),
        })
    }

    async fn broadcast_transaction(&self, _signed_tx: &SignedTx) -> ChainResult<TxHash> {
        Err(ChainError::Unsupported {
            chain_id: self.config.chain_id.to_string(),
            reason: "Bitcoin broadcast not yet implemented".into(),
        })
    }

    async fn wait_for_confirmation(
        &self,
        _tx_hash: &TxHash,
        _confirmations: u32,
    ) -> ChainResult<TxReceipt> {
        Err(ChainError::Unsupported {
            chain_id: self.config.chain_id.to_string(),
            reason: "Bitcoin confirmation polling not yet implemented".into(),
        })
    }

    async fn is_connected(&self) -> bool {
        let url = "https://blockstream.info/api/blocks/tip/height";
        self.http.get(url).send().await.is_ok()
    }
}
