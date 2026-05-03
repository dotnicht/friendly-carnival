use chrono::Utc;
use db::{
    queries::wallets::{self, WalletAddressRow, WalletRow},
    DbPool,
};
use proto_gen::wallet::{
    wallet_service_server::WalletService, AddAddressRequest, AddAddressResponse, AddWalletRequest,
    AddWalletResponse, ListWalletsRequest, ListWalletsResponse, RemoveWalletRequest,
    RemoveWalletResponse, SetMasterWalletRequest, SetMasterWalletResponse, Wallet, WalletAddress,
};
use std::sync::Arc;
use tonic::{Request, Response, Status};
use uuid::Uuid;

pub struct WalletServiceImpl {
    db: Arc<DbPool>,
}

impl WalletServiceImpl {
    pub fn new(db: Arc<DbPool>) -> Self {
        Self { db }
    }
}

fn db_wallet_to_proto(w: &WalletRow, addresses: Vec<WalletAddressRow>) -> Wallet {
    Wallet {
        id: w.id.clone(),
        name: w.name.clone(),
        signer_type: w.signer_type.parse().unwrap_or(0),
        hsm_key_id: w.hsm_key_id.clone().unwrap_or_default(),
        is_master: w.is_master != 0,
        created_at: w.created_at,
        addresses: addresses
            .into_iter()
            .map(|a| WalletAddress {
                wallet_id: a.wallet_id,
                chain_id: a.chain_id,
                address: a.address,
                derivation_path: a.derivation_path.unwrap_or_default(),
            })
            .collect(),
    }
}

#[tonic::async_trait]
impl WalletService for WalletServiceImpl {
    async fn list_wallets(
        &self,
        _req: Request<ListWalletsRequest>,
    ) -> Result<Response<ListWalletsResponse>, Status> {
        let rows = wallets::list_wallets(&self.db)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        let mut wallet_protos = vec![];
        for row in &rows {
            let addrs = wallets::list_addresses(&self.db, &row.id)
                .await
                .unwrap_or_default();
            wallet_protos.push(db_wallet_to_proto(row, addrs));
        }

        Ok(Response::new(ListWalletsResponse {
            wallets: wallet_protos,
        }))
    }

    async fn add_wallet(
        &self,
        req: Request<AddWalletRequest>,
    ) -> Result<Response<AddWalletResponse>, Status> {
        let r = req.into_inner();
        let signer_type_str = match r.signer_type {
            1 => "hsm",
            2 => "software",
            _ => return Err(Status::invalid_argument("invalid signer_type")),
        };

        let row = WalletRow {
            id: Uuid::new_v4().to_string(),
            name: r.name,
            signer_type: signer_type_str.into(),
            hsm_key_id: if r.hsm_key_id.is_empty() {
                None
            } else {
                Some(r.hsm_key_id)
            },
            is_master: 0,
            created_at: Utc::now().timestamp(),
        };

        wallets::insert_wallet(&self.db, &row)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        Ok(Response::new(AddWalletResponse {
            wallet: Some(db_wallet_to_proto(&row, vec![])),
        }))
    }

    async fn remove_wallet(
        &self,
        req: Request<RemoveWalletRequest>,
    ) -> Result<Response<RemoveWalletResponse>, Status> {
        wallets::delete_wallet(&self.db, &req.into_inner().id)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(RemoveWalletResponse {}))
    }

    async fn set_master_wallet(
        &self,
        req: Request<SetMasterWalletRequest>,
    ) -> Result<Response<SetMasterWalletResponse>, Status> {
        wallets::set_master(&self.db, &req.into_inner().id)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(SetMasterWalletResponse {}))
    }

    async fn add_address(
        &self,
        req: Request<AddAddressRequest>,
    ) -> Result<Response<AddAddressResponse>, Status> {
        let r = req.into_inner();
        let addr_row = WalletAddressRow {
            wallet_id: r.wallet_id.clone(),
            chain_id: r.chain_id.clone(),
            address: r.address.clone(),
            derivation_path: if r.derivation_path.is_empty() {
                None
            } else {
                Some(r.derivation_path.clone())
            },
        };

        wallets::insert_address(&self.db, &addr_row)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        Ok(Response::new(AddAddressResponse {
            address: Some(WalletAddress {
                wallet_id: r.wallet_id,
                chain_id: r.chain_id,
                address: r.address,
                derivation_path: r.derivation_path,
            }),
        }))
    }
}
