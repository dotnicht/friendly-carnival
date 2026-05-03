use anyhow::Result;
use async_trait::async_trait;

#[derive(Debug, Clone)]
pub struct CexBalance {
    pub asset: String,
    pub free: String,
    pub locked: String,
    pub usd_value: Option<f64>,
}

#[async_trait]
pub trait CexClient: Send + Sync {
    fn exchange_name(&self) -> &str;
    async fn get_balances(&self) -> Result<Vec<CexBalance>>;
    async fn withdraw(
        &self,
        asset: &str,
        amount: &str,
        destination_address: &str,
        network: Option<&str>,
    ) -> Result<String>; // returns withdrawal ID
}
