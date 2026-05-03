use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasFundParams {
    pub chain_id: String,
    pub from_wallet_id: String,  // master wallet funds gas
    pub to_address: String,       // target wallet address
    pub amount_raw: String,       // native token amount to send
}
