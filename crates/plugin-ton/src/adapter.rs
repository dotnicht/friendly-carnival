use async_trait::async_trait;
use chain_core::{
    error::{ChainError, ChainResult},
    plugin::ChainPlugin,
    types::*,
};
use serde::Deserialize;

const TON_API_URL: &str = "https://tonapi.io/v2";

pub struct TonAdapter {
    chain_id: ChainId,
    http: reqwest::Client,
    api_token: Option<String>,
}

impl TonAdapter {
    pub fn new() -> Self {
        Self {
            chain_id: ChainId::named("ton"),
            http: reqwest::Client::new(),
            api_token: std::env::var("TONAPI_TOKEN").ok(),
        }
    }

    fn request(&self, url: &str) -> reqwest::RequestBuilder {
        let req = self.http.get(url);
        if let Some(token) = &self.api_token {
            req.header("Authorization", format!("Bearer {token}"))
        } else {
            req
        }
    }
}

impl Default for TonAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Deserialize)]
struct TonAccountResponse {
    balance: String,
}

#[async_trait]
impl ChainPlugin for TonAdapter {
    fn chain_id(&self) -> &ChainId {
        &self.chain_id
    }

    fn display_name(&self) -> &str {
        "TON"
    }

    async fn get_native_balance(&self, address: &Address) -> ChainResult<TokenBalance> {
        let url = format!("{TON_API_URL}/accounts/{}", address.0);
        let resp: TonAccountResponse = self
            .request(&url)
            .send()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?
            .json()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        Ok(TokenBalance {
            chain_id: self.chain_id.clone(),
            token_address: TokenAddress::native(),
            token_symbol: "TON".into(),
            token_decimals: 9,
            raw_amount: resp.balance,
            usd_value: None,
        })
    }

    async fn get_token_balances(
        &self,
        address: &Address,
        _tokens: &[TokenAddress],
    ) -> ChainResult<Vec<TokenBalance>> {
        self.discover_token_balances(address).await
    }

    async fn discover_token_balances(&self, address: &Address) -> ChainResult<Vec<TokenBalance>> {
        #[derive(Deserialize)]
        struct JettonBalance {
            balance: String,
            jetton: JettonInfo,
        }
        #[derive(Deserialize)]
        struct JettonInfo {
            address: String,
            symbol: Option<String>,
            decimals: Option<u8>,
        }
        #[derive(Deserialize)]
        struct JettonsResponse {
            balances: Vec<JettonBalance>,
        }

        let url = format!("{TON_API_URL}/accounts/{}/jettons", address.0);
        let resp: JettonsResponse = self
            .request(&url)
            .send()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?
            .json()
            .await
            .map_err(|e| ChainError::Rpc(e.to_string()))?;

        Ok(resp
            .balances
            .into_iter()
            .filter(|b| b.balance != "0")
            .map(|b| TokenBalance {
                chain_id: self.chain_id.clone(),
                token_address: TokenAddress::new(&b.jetton.address),
                token_symbol: b.jetton.symbol.unwrap_or_default(),
                token_decimals: b.jetton.decimals.unwrap_or(9),
                raw_amount: b.balance,
                usd_value: None,
            })
            .collect())
    }

    async fn estimate_gas(&self, _tx: &TxRequest) -> ChainResult<GasEstimate> {
        Ok(GasEstimate {
            units: 1,
            unit_price_raw: "10000000".into(), // 0.01 TON
            total_fee_raw: "10000000".into(),
            total_fee_usd: None,
        })
    }

    async fn build_transaction(&self, _tx: &TxRequest) -> ChainResult<UnsignedTx> {
        Err(ChainError::Unsupported {
            chain_id: self.chain_id.to_string(),
            reason: "TON tx building not yet implemented".into(),
        })
    }

    async fn broadcast_transaction(&self, _signed_tx: &SignedTx) -> ChainResult<TxHash> {
        Err(ChainError::Unsupported {
            chain_id: self.chain_id.to_string(),
            reason: "TON broadcast not yet implemented".into(),
        })
    }

    async fn wait_for_confirmation(
        &self,
        _tx_hash: &TxHash,
        _confirmations: u32,
    ) -> ChainResult<TxReceipt> {
        Err(ChainError::Unsupported {
            chain_id: self.chain_id.to_string(),
            reason: "TON confirmation polling not yet implemented".into(),
        })
    }

    async fn is_connected(&self) -> bool {
        self.request(&format!("{TON_API_URL}/status"))
            .send()
            .await
            .is_ok()
    }
}
