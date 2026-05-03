use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CexWithdrawParams {
    pub cex_account_id: String,
    pub asset: String,
    pub amount: String,
    pub destination_address: String,
    pub network: Option<String>,
}
