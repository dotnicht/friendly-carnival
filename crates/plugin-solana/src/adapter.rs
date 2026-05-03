use async_trait::async_trait;
use chain_core::{
    error::{ChainError, ChainResult},
    plugin::ChainPlugin,
    types::*,
};
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;

pub struct SolanaAdapter {
    chain_id: ChainId,
    client: RpcClient,
}

impl SolanaAdapter {
    pub fn new(rpc_url: String) -> Self {
        Self {
            chain_id: ChainId::named("solana"),
            client: RpcClient::new(rpc_url),
        }
    }
}

#[async_trait]
impl ChainPlugin for SolanaAdapter {
    fn chain_id(&self) -> &ChainId {
        &self.chain_id
    }

    fn display_name(&self) -> &str {
        "Solana"
    }

    async fn get_native_balance(&self, address: &Address) -> ChainResult<TokenBalance> {
        let pubkey = Pubkey::from_str(&address.0)
            .map_err(|e| ChainError::Rpc(format!("invalid Solana address: {e}")))?;

        let lamports = self
            .client
            .get_balance(&pubkey)
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        Ok(TokenBalance {
            chain_id: self.chain_id.clone(),
            token_address: TokenAddress::native(),
            token_symbol: "SOL".into(),
            token_decimals: 9,
            raw_amount: lamports.to_string(),
            usd_value: None,
        })
    }

    async fn get_token_balances(
        &self,
        address: &Address,
        _tokens: &[TokenAddress],
    ) -> ChainResult<Vec<TokenBalance>> {
        let pubkey = Pubkey::from_str(&address.0)
            .map_err(|e| ChainError::Rpc(format!("invalid Solana address: {e}")))?;

        let token_accounts = self
            .client
            .get_token_accounts_by_owner(
                &pubkey,
                solana_client::rpc_request::TokenAccountsFilter::ProgramId(
                    spl_token::id(),
                ),
            )
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        let mut balances = vec![];
        for account in token_accounts {
            use solana_account_decoder::UiAccountData;
            if let UiAccountData::Json(parsed) = &account.account.data {
                let info = &parsed.parsed["info"];
                let mint = info["mint"].as_str().unwrap_or_default();
                let amount = info["tokenAmount"]["amount"]
                    .as_str()
                    .unwrap_or("0")
                    .to_string();
                let decimals = info["tokenAmount"]["decimals"].as_u64().unwrap_or(0) as u8;

                if amount != "0" {
                    balances.push(TokenBalance {
                        chain_id: self.chain_id.clone(),
                        token_address: TokenAddress::new(mint),
                        token_symbol: String::new(),
                        token_decimals: decimals,
                        raw_amount: amount,
                        usd_value: None,
                    });
                }
            }
        }
        Ok(balances)
    }

    async fn discover_token_balances(&self, address: &Address) -> ChainResult<Vec<TokenBalance>> {
        self.get_token_balances(address, &[]).await
    }

    async fn estimate_gas(&self, _tx: &TxRequest) -> ChainResult<GasEstimate> {
        Ok(GasEstimate {
            units: 5000,
            unit_price_raw: "1".into(),
            total_fee_raw: "5000".into(), // 5000 lamports
            total_fee_usd: None,
        })
    }

    async fn build_transaction(&self, _tx: &TxRequest) -> ChainResult<UnsignedTx> {
        Err(ChainError::Unsupported {
            chain_id: self.chain_id.to_string(),
            reason: "Solana tx building not yet implemented".into(),
        })
    }

    async fn broadcast_transaction(&self, signed_tx: &SignedTx) -> ChainResult<TxHash> {
        use solana_sdk::transaction::Transaction;
        let tx: Transaction = bincode::deserialize(&signed_tx.bytes)
            .map_err(|e| ChainError::Serialization(e.to_string()))?;

        let sig = self
            .client
            .send_and_confirm_transaction(&tx)
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        Ok(TxHash::new(sig.to_string()))
    }

    async fn wait_for_confirmation(
        &self,
        tx_hash: &TxHash,
        _confirmations: u32,
    ) -> ChainResult<TxReceipt> {
        use solana_sdk::signature::Signature;
        use std::str::FromStr;

        let sig = Signature::from_str(&tx_hash.0)
            .map_err(|e| ChainError::Rpc(format!("invalid signature: {e}")))?;

        loop {
            let statuses = self
                .client
                .get_signature_statuses(&[sig])
                .await
                .map_err(|e| ChainError::Rpc(e.to_string()))?;

            if let Some(Some(status)) = statuses.value.into_iter().next() {
                if status.satisfies_commitment(
                    solana_sdk::commitment_config::CommitmentConfig::confirmed(),
                ) {
                    return Ok(TxReceipt {
                        tx_hash: tx_hash.clone(),
                        chain_id: self.chain_id.clone(),
                        block_number: status.slot,
                        success: status.err.is_none(),
                        gas_used: None,
                    });
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    }

    async fn is_connected(&self) -> bool {
        self.client.get_health().await.is_ok()
    }
}
