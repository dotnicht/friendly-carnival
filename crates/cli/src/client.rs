use anyhow::{Context, Result};
use proto_gen::{
    balance::{balance_service_client::BalanceServiceClient, GetPortfolioRequest},
    wallet::{
        wallet_service_client::WalletServiceClient, AddAddressRequest, AddWalletRequest,
        ListWalletsRequest, SetMasterWalletRequest,
    },
    workflow::{workflow_service_client::WorkflowServiceClient, AggregationConfig},
};
use tonic::transport::Channel;

pub struct Clients {
    pub wallet:   WalletServiceClient<Channel>,
    pub balance:  BalanceServiceClient<Channel>,
    pub workflow: WorkflowServiceClient<Channel>,
}

impl Clients {
    pub async fn connect(server_url: &str) -> Result<Self> {
        let channel = Channel::from_shared(server_url.to_owned())
            .context("invalid server URL")?
            .connect()
            .await
            .with_context(|| format!("connecting to {server_url} — is the server running?"))?;

        Ok(Self {
            wallet:   WalletServiceClient::new(channel.clone()),
            balance:  BalanceServiceClient::new(channel.clone()),
            workflow: WorkflowServiceClient::new(channel),
        })
    }

    pub async fn get_portfolio(&mut self, wallet_ids: Vec<String>) -> Result<proto_gen::balance::Portfolio> {
        self.balance
            .get_portfolio(GetPortfolioRequest { wallet_ids })
            .await
            .context("GetPortfolio")?
            .into_inner()
            .pipe(Ok)
    }

    pub async fn list_wallets(&mut self) -> Result<Vec<proto_gen::wallet::Wallet>> {
        Ok(self
            .wallet
            .list_wallets(ListWalletsRequest {})
            .await
            .context("ListWallets")?
            .into_inner()
            .wallets)
    }

    pub async fn plan_aggregation(
        &mut self,
        cfg: AggregationConfig,
    ) -> Result<proto_gen::workflow::WorkflowPlan> {
        self.workflow
            .plan_aggregation(cfg)
            .await
            .context("PlanAggregation")?
            .into_inner()
            .pipe(Ok)
    }
}

// Tiny helper to avoid unwrap chains — equivalent to .pipe() in functional style.
trait Pipe: Sized {
    fn pipe<F, R>(self, f: F) -> R where F: FnOnce(Self) -> R { f(self) }
}
impl<T> Pipe for T {}
