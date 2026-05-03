use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveParams {
    pub chain_id: String,
    pub wallet_id: String,
    pub token_address: String,
    pub spender_address: String,
    pub amount_raw: String,
}
