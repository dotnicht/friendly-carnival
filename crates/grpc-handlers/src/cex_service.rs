use proto_gen::cex::{
    cex_service_server::CexService, AddCexAccountRequest, AddCexAccountResponse, CexAccount,
    GetCexBalancesRequest, GetCexBalancesResponse, ListCexAccountsRequest,
    ListCexAccountsResponse, RemoveCexAccountRequest, RemoveCexAccountResponse,
};
use tonic::{Request, Response, Status};

pub struct CexServiceImpl;

#[tonic::async_trait]
impl CexService for CexServiceImpl {
    async fn list_cex_accounts(
        &self,
        _req: Request<ListCexAccountsRequest>,
    ) -> Result<Response<ListCexAccountsResponse>, Status> {
        Ok(Response::new(ListCexAccountsResponse { accounts: vec![] }))
    }

    async fn add_cex_account(
        &self,
        _req: Request<AddCexAccountRequest>,
    ) -> Result<Response<AddCexAccountResponse>, Status> {
        Err(Status::unimplemented("CEX account management — Phase 3"))
    }

    async fn remove_cex_account(
        &self,
        _req: Request<RemoveCexAccountRequest>,
    ) -> Result<Response<RemoveCexAccountResponse>, Status> {
        Err(Status::unimplemented("CEX account management — Phase 3"))
    }

    async fn get_cex_balances(
        &self,
        _req: Request<GetCexBalancesRequest>,
    ) -> Result<Response<GetCexBalancesResponse>, Status> {
        Err(Status::unimplemented("CEX balances — Phase 3"))
    }
}
