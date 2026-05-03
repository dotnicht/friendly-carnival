use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferParams {
    pub chain_id: String,
    pub wallet_id: String,
    pub from_address: String,
    pub to_address: String,
    pub token_address: String,
    pub amount_raw: String,
}
