use chain_core::{plugin::PluginRegistry, types::Address};
use chrono::Utc;
use db::{
    queries::{balances, wallets},
    DbPool,
};
use futures::StreamExt;
use pricing::PriceOracle;
use proto_gen::{
    balance::{
        balance_service_server::BalanceService, GetPortfolioRequest, GetWalletBalancesRequest,
        Portfolio, PortfolioUpdate, RefreshBalancesRequest, RefreshBalancesResponse, WalletBalances,
    },
    common::TokenBalance as ProtoTokenBalance,
};
use std::sync::Arc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::{Request, Response, Status};

pub struct BalanceServiceImpl {
    registry: Arc<PluginRegistry>,
    db: Arc<DbPool>,
    pricing: Arc<PriceOracle>,
}

impl BalanceServiceImpl {
    pub fn new(registry: Arc<PluginRegistry>, db: Arc<DbPool>, pricing: Arc<PriceOracle>) -> Self {
        Self { registry, db, pricing }
    }

    async fn fetch_wallet_balances(
        &self,
        wallet_id: &str,
        wallet_name: &str,
        chain_filter: Option<&str>,
    ) -> Result<WalletBalances, anyhow::Error> {
        let addresses = wallets::list_addresses(&self.db, wallet_id).await?;
        let mut all_balances: Vec<ProtoTokenBalance> = vec![];
        let mut total_usd = 0.0f64;

        for addr_row in &addresses {
            if let Some(cf) = chain_filter {
                if addr_row.chain_id != cf {
                    continue;
                }
            }

            let chain_id = chain_core::types::ChainId::named(&addr_row.chain_id);
            let plugin = match self.registry.get(&chain_id) {
                Some(p) => p,
                None => continue,
            };

            let address = Address::new(&addr_row.address);
            let mut chain_balances = vec![];

            if let Ok(native) = plugin.get_native_balance(&address).await {
                chain_balances.push(native);
            }
            if let Ok(tokens) = plugin.discover_token_balances(&address).await {
                chain_balances.extend(tokens);
            }

            // Enrich with USD prices.
            for mut bal in chain_balances {
                if bal.raw_amount == "0" {
                    continue;
                }

                if bal.usd_value.is_none() {
                    if let Some(cg_id) =
                        pricing::coingecko::symbol_to_coingecko_id(&bal.token_symbol)
                    {
                        if let Ok(Some(price)) = self.pricing.get_price_usd(cg_id).await {
                            let amount = bal.amount_f64();
                            bal.usd_value = Some(amount * price);
                        }
                    }
                }

                if let Some(uv) = bal.usd_value {
                    total_usd += uv;
                }

                // Cache to DB.
                let _ = balances::upsert_balance(
                    &self.db,
                    &balances::BalanceCacheRow {
                        wallet_id: wallet_id.to_owned(),
                        chain_id: bal.chain_id.to_string(),
                        token_address: bal.token_address.0.clone(),
                        amount: bal.raw_amount.clone(),
                        usd_value: bal.usd_value,
                        updated_at: Utc::now().timestamp(),
                    },
                )
                .await;

                all_balances.push(ProtoTokenBalance {
                    chain_id: bal.chain_id.to_string(),
                    token_address: bal.token_address.0,
                    token_symbol: bal.token_symbol,
                    token_decimals: bal.token_decimals as u32,
                    raw_amount: bal.raw_amount,
                    usd_value: bal.usd_value.unwrap_or(0.0),
                    usd_value_available: bal.usd_value.is_some(),
                });
            }
        }

        Ok(WalletBalances {
            wallet_id: wallet_id.to_owned(),
            wallet_name: wallet_name.to_owned(),
            balances: all_balances,
            total_usd_value: format!("{total_usd:.2}"),
        })
    }
}

#[tonic::async_trait]
impl BalanceService for BalanceServiceImpl {
    type StreamPortfolioUpdatesStream = ReceiverStream<Result<PortfolioUpdate, Status>>;

    async fn get_portfolio(
        &self,
        req: Request<GetPortfolioRequest>,
    ) -> Result<Response<Portfolio>, Status> {
        let filter_ids = req.into_inner().wallet_ids;
        let all_wallets = wallets::list_wallets(&self.db)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        let wallets_to_query: Vec<_> = all_wallets
            .iter()
            .filter(|w| filter_ids.is_empty() || filter_ids.contains(&w.id))
            .collect();

        let mut wallet_balances = vec![];
        let mut grand_total = 0.0f64;

        for w in wallets_to_query {
            match self.fetch_wallet_balances(&w.id, &w.name, None).await {
                Ok(wb) => {
                    grand_total += wb.total_usd_value.parse::<f64>().unwrap_or(0.0);
                    wallet_balances.push(wb);
                }
                Err(e) => {
                    tracing::warn!("failed to fetch balances for wallet {}: {e}", w.id);
                }
            }
        }

        Ok(Response::new(Portfolio {
            wallets: wallet_balances,
            total_usd_value: format!("{grand_total:.2}"),
            updated_at: Utc::now().timestamp(),
        }))
    }

    async fn get_wallet_balances(
        &self,
        req: Request<GetWalletBalancesRequest>,
    ) -> Result<Response<WalletBalances>, Status> {
        let r = req.into_inner();
        let wallet = wallets::list_wallets(&self.db)
            .await
            .map_err(|e| Status::internal(e.to_string()))?
            .into_iter()
            .find(|w| w.id == r.wallet_id)
            .ok_or_else(|| Status::not_found("wallet not found"))?;

        let chain_filter = if r.chain_id.is_empty() {
            None
        } else {
            Some(r.chain_id.as_str())
        };

        let wb = self
            .fetch_wallet_balances(&wallet.id, &wallet.name, chain_filter)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        Ok(Response::new(wb))
    }

    async fn stream_portfolio_updates(
        &self,
        req: Request<GetPortfolioRequest>,
    ) -> Result<Response<Self::StreamPortfolioUpdatesStream>, Status> {
        let (tx, rx) = tokio::sync::mpsc::channel(32);
        // TODO: implement live streaming with polling interval.
        // For now, sends one snapshot then closes.
        let filter_ids = req.into_inner().wallet_ids;
        let registry = self.registry.clone();
        let db = self.db.clone();
        let pricing = self.pricing.clone();

        tokio::spawn(async move {
            let service = BalanceServiceImpl { registry, db, pricing };
            let all_wallets = match wallets::list_wallets(&service.db).await {
                Ok(w) => w,
                Err(_) => return,
            };
            for w in &all_wallets {
                if !filter_ids.is_empty() && !filter_ids.contains(&w.id) {
                    continue;
                }
                if let Ok(wb) = service.fetch_wallet_balances(&w.id, &w.name, None).await {
                    for b in wb.balances {
                        let update = PortfolioUpdate {
                            wallet_id: w.id.clone(),
                            chain_id: b.chain_id.clone(),
                            balance: Some(b),
                            new_total_usd_value: wb.total_usd_value.clone(),
                        };
                        if tx.send(Ok(update)).await.is_err() {
                            return;
                        }
                    }
                }
            }
        });

        Ok(Response::new(ReceiverStream::new(rx)))
    }

    async fn refresh_balances(
        &self,
        _req: Request<RefreshBalancesRequest>,
    ) -> Result<Response<RefreshBalancesResponse>, Status> {
        Ok(Response::new(RefreshBalancesResponse {
            refreshed_at: Utc::now().timestamp(),
        }))
    }
}
