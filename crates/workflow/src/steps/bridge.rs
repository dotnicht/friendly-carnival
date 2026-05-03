use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeParams {
    pub from_chain_id: String,
    pub to_chain_id: String,
    pub wallet_id: String,
    pub from_address: String,
    pub to_address: String,
    pub from_token: String,
    pub to_token: String,
    pub amount_raw: String,
    pub slippage_bps: f64,
    pub route_json: Option<String>,
    pub quoted_at: Option<i64>,
    /// Source-chain tx hash, set after broadcast to enable background polling.
    pub src_tx_hash: Option<String>,
}
