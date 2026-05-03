use alloy::{
    network::Ethereum,
    primitives::{Address as AlloyAddress, U256},
    providers::{Provider, ProviderBuilder, RootProvider},
    rpc::types::TransactionRequest,
};
use anyhow::{Context, Result};
use async_trait::async_trait;
use chain_core::{
    error::{ChainError, ChainResult},
    plugin::ChainPlugin,
    types::*,
};
use std::str::FromStr;
use std::sync::Arc;

use crate::chain_configs::EvmChainConfig;

pub struct EvmAdapter {
    config: EvmChainConfig,
    provider: Arc<dyn Provider<Ethereum> + Send + Sync>,
}

impl EvmAdapter {
    pub fn new(config: EvmChainConfig) -> Result<Self> {
        let rpc_url = config
            .rpc_urls
            .first()
            .context("no RPC URL configured for EVM chain")?
            .parse()
            .context("invalid RPC URL")?;

        let provider = ProviderBuilder::new()
            .disable_recommended_fillers()
            .connect_http(rpc_url);

        Ok(Self {
            config,
            provider: Arc::new(provider),
        })
    }
}

#[async_trait]
impl ChainPlugin for EvmAdapter {
    fn chain_id(&self) -> &ChainId {
        &self.config.chain_id
    }

    fn display_name(&self) -> &str {
        self.config.name
    }

    async fn get_native_balance(&self, address: &Address) -> ChainResult<TokenBalance> {
        let addr = parse_evm_address(&address.0)?;
        let balance = self
            .provider
            .get_balance(addr)
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        Ok(TokenBalance {
            chain_id: self.config.chain_id.clone(),
            token_address: TokenAddress::native(),
            token_symbol: self.config.native_symbol.to_owned(),
            token_decimals: self.config.native_decimals,
            raw_amount: balance.to_string(),
            usd_value: None,
        })
    }

    async fn get_token_balances(
        &self,
        address: &Address,
        tokens: &[TokenAddress],
    ) -> ChainResult<Vec<TokenBalance>> {
        let wallet_addr = parse_evm_address(&address.0)?;

        let token_addrs: Vec<AlloyAddress> = tokens
            .iter()
            .filter(|t| !t.is_native())
            .filter_map(|t| AlloyAddress::from_str(&t.0).ok())
            .collect();

        if token_addrs.is_empty() {
            return Ok(vec![]);
        }

        let balances =
            crate::multicall::batch_erc20_balances(self.provider.as_ref(), wallet_addr, &token_addrs)
                .await
                .map_err(|e| ChainError::Rpc(e.to_string()))?;

        Ok(balances
            .into_iter()
            .filter(|(_, amount)| *amount > U256::ZERO)
            .map(|(addr, amount)| TokenBalance {
                chain_id: self.config.chain_id.clone(),
                token_address: TokenAddress::new(format!("{addr:#x}")),
                token_symbol: String::new(),
                token_decimals: 18,
                raw_amount: amount.to_string(),
                usd_value: None,
            })
            .collect())
    }

    async fn discover_token_balances(&self, address: &Address) -> ChainResult<Vec<TokenBalance>> {
        let well_known = well_known_tokens(
            self.config.chain_id.as_evm_chain_id().unwrap_or_default(),
        );
        if well_known.is_empty() {
            return Ok(vec![]);
        }
        let tokens: Vec<TokenAddress> = well_known
            .iter()
            .map(|(addr, _, _)| TokenAddress::new(*addr))
            .collect();
        let mut balances = self.get_token_balances(address, &tokens).await?;

        for b in &mut balances {
            if let Some((_, symbol, decimals)) = well_known
                .iter()
                .find(|(addr, _, _)| b.token_address.0.to_lowercase() == addr.to_lowercase())
            {
                b.token_symbol = symbol.to_string();
                b.token_decimals = *decimals;
            }
        }
        Ok(balances)
    }

    async fn estimate_gas(&self, tx: &TxRequest) -> ChainResult<GasEstimate> {
        let from = parse_evm_address(&tx.from.0)?;
        let to = parse_evm_address(&tx.to.0)?;
        let value = if tx.token.is_native() {
            U256::from_str(&tx.amount_raw).unwrap_or(U256::ZERO)
        } else {
            U256::ZERO
        };

        let req = TransactionRequest::default()
            .from(from)
            .to(to)
            .value(value);

        let units = self
            .provider
            .estimate_gas(req)
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        let gas_price = self
            .provider
            .get_gas_price()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        let total_fee = U256::from(units) * U256::from(gas_price);

        Ok(GasEstimate {
            units,
            unit_price_raw: gas_price.to_string(),
            total_fee_raw: total_fee.to_string(),
            total_fee_usd: None,
        })
    }

    async fn build_transaction(&self, tx: &TxRequest) -> ChainResult<UnsignedTx> {
        let from = parse_evm_address(&tx.from.0)?;
        let to = parse_evm_address(&tx.to.0)?;
        let value = if tx.token.is_native() {
            U256::from_str(&tx.amount_raw).unwrap_or(U256::ZERO)
        } else {
            U256::ZERO
        };

        let nonce = self
            .provider
            .get_transaction_count(from)
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        let chain_id_u64 = self
            .config
            .chain_id
            .as_evm_chain_id()
            .ok_or_else(|| ChainError::Rpc("not an EVM chain".into()))?;

        let fees = self
            .provider
            .estimate_eip1559_fees()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        let gas = self.estimate_gas(tx).await?;

        let tx_obj = alloy::consensus::TxEip1559 {
            chain_id: chain_id_u64,
            nonce,
            gas_limit: gas.units,
            max_fee_per_gas: fees.max_fee_per_gas,
            max_priority_fee_per_gas: fees.max_priority_fee_per_gas,
            to: alloy::primitives::TxKind::Call(to),
            value,
            access_list: Default::default(),
            input: tx.data.clone().unwrap_or_default().into(),
        };

        use alloy::consensus::SignableTransaction;
        let mut buf = vec![];
        tx_obj.encode_for_signing(&mut buf);

        Ok(UnsignedTx {
            chain_id: self.config.chain_id.clone(),
            bytes: buf,
            description: format!(
                "Transfer {} on {}",
                self.config.native_symbol, self.config.name
            ),
            estimated_fee_raw: Some(gas.total_fee_raw),
        })
    }

    async fn broadcast_transaction(&self, signed_tx: &SignedTx) -> ChainResult<TxHash> {
        let tx_hash = self
            .provider
            .send_raw_transaction(&signed_tx.bytes)
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?
            .tx_hash()
            .to_string();
        Ok(TxHash::new(tx_hash))
    }

    async fn wait_for_confirmation(
        &self,
        tx_hash: &TxHash,
        confirmations: u32,
    ) -> ChainResult<TxReceipt> {
        use alloy::primitives::B256;

        let hash = B256::from_str(&tx_hash.0)
            .map_err(|e| ChainError::Rpc(format!("invalid tx hash: {e}")))?;

        loop {
            if let Ok(Some(receipt)) = self.provider.get_transaction_receipt(hash).await {
                let tx_block = receipt.block_number.unwrap_or(0);
                let current = self.provider.get_block_number().await.unwrap_or(tx_block);

                if current >= tx_block + confirmations as u64 {
                    return Ok(TxReceipt {
                        tx_hash: tx_hash.clone(),
                        chain_id: self.config.chain_id.clone(),
                        block_number: tx_block,
                        success: receipt.status(),
                        gas_used: Some(receipt.gas_used),
                    });
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        }
    }

    async fn is_connected(&self) -> bool {
        self.provider.get_block_number().await.is_ok()
    }
}

fn parse_evm_address(s: &str) -> ChainResult<AlloyAddress> {
    AlloyAddress::from_str(s).map_err(|e| ChainError::Rpc(format!("invalid address {s}: {e}")))
}

fn well_known_tokens(chain_id: u64) -> Vec<(&'static str, &'static str, u8)> {
    match chain_id {
        1 => vec![
            ("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", "USDC", 6),
            ("0xdAC17F958D2ee523a2206206994597C13D831ec7", "USDT", 6),
            ("0x6B175474E89094C44Da98b954EedeAC495271d0F", "DAI", 18),
            ("0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", "WETH", 18),
        ],
        42161 => vec![
            ("0xFF970A61A04b1cA14834A43f5dE4533eBDDB5CC8", "USDC.e", 6),
            ("0xaf88d065e77c8cC2239327C5EDb3A432268e5831", "USDC", 6),
            ("0x82aF49447D8a07e3bd95BD0d56f35241523fBab1", "WETH", 18),
        ],
        137 => vec![
            ("0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174", "USDC.e", 6),
            ("0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359", "USDC", 6),
            ("0xc2132D05D31c914a87C6611C10748AEb04B58e8F", "USDT", 6),
            ("0x7ceB23fD6bC0adD59E62ac25578270cFf1b9f619", "WETH", 18),
        ],
        56 => vec![
            ("0x8AC76a51cc950d9822D68b83fE1Ad97B32Cd580d", "USDC", 18),
            ("0x55d398326f99059fF775485246999027B3197955", "USDT", 18),
            ("0xbb4CdB9CBd36B01bD1cBaEBF2De08d9173bc095c", "WBNB", 18),
        ],
        _ => vec![],
    }
}
