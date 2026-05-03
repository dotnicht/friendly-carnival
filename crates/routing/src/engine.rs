use anyhow::Result;
use chain_core::types::ChainId;

use crate::lifi::{LifiClient, LifiQuoteRequest, LifiRoute};

pub struct RouteEngine {
    lifi: LifiClient,
}

impl RouteEngine {
    pub fn new() -> Self {
        Self {
            lifi: LifiClient::new(),
        }
    }

    /// Get the best route to move `amount_raw` of `from_token` on `from_chain`
    /// into `to_token` on `to_chain`, signing from `from_address`.
    pub async fn best_route(
        &self,
        from_chain: &ChainId,
        to_chain: &ChainId,
        from_token: &str,
        to_token: &str,
        amount_raw: &str,
        from_address: &str,
        slippage_bps: f64,
    ) -> Result<LifiRoute> {
        let slippage_pct = slippage_bps / 100.0;

        let req = LifiQuoteRequest {
            from_chain: from_chain.to_string(),
            to_chain: to_chain.to_string(),
            from_token: from_token.to_owned(),
            to_token: to_token.to_owned(),
            from_amount: amount_raw.to_owned(),
            from_address: from_address.to_owned(),
            to_address: None,
            slippage: slippage_pct,
        };

        self.lifi.get_quote(&req).await
    }
}

impl Default for RouteEngine {
    fn default() -> Self {
        Self::new()
    }
}
