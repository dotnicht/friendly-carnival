use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapParams {
    pub chain_id: String,
    pub wallet_id: String,
    pub from_address: String,
    pub from_token: String,
    pub to_token: String,
    pub amount_raw: String,
    pub slippage_bps: f64,
    /// Serialized LiFi route JSON (re-quoted before execution if stale).
    pub route_json: Option<String>,
    pub quoted_at: Option<i64>,
}
