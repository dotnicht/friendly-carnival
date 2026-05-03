use alloy::{
    network::Ethereum,
    primitives::{address, Address as AlloyAddress, U256},
    providers::Provider,
    rpc::types::TransactionRequest,
    sol,
    sol_types::SolCall,
};
use anyhow::Result;

sol! {
    #[allow(missing_docs)]
    interface IMulticall3 {
        struct Call3 {
            address target;
            bool allowFailure;
            bytes callData;
        }
        struct Result {
            bool success;
            bytes returnData;
        }
        function aggregate3(Call3[] calldata calls) external payable returns (Result[] memory returnData);
    }
}

sol! {
    #[allow(missing_docs)]
    interface IERC20 {
        function balanceOf(address account) external view returns (uint256);
    }
}

pub const MULTICALL3_ADDRESS: AlloyAddress =
    address!("cA11bde05977b3631167028862bE2a173976CA11");

pub async fn batch_erc20_balances(
    provider: &(dyn Provider<Ethereum> + Send + Sync),
    wallet_address: AlloyAddress,
    token_addresses: &[AlloyAddress],
) -> Result<Vec<(AlloyAddress, U256)>> {
    if token_addresses.is_empty() {
        return Ok(vec![]);
    }

    let calls: Vec<IMulticall3::Call3> = token_addresses
        .iter()
        .map(|&token| {
            let call_data = IERC20::balanceOfCall { account: wallet_address }.abi_encode();
            IMulticall3::Call3 {
                target: token,
                allowFailure: true,
                callData: call_data.into(),
            }
        })
        .collect();

    let aggregate_call = IMulticall3::aggregate3Call { calls };
    let encoded = aggregate_call.abi_encode();

    let result = provider
        .call(
            TransactionRequest::default()
                .to(MULTICALL3_ADDRESS)
                .input(encoded.into()),
        )
        .await?;

    // abi_decode_returns for aggregate3 returns the Vec<Result> directly.
    let results: Vec<IMulticall3::Result> =
        IMulticall3::aggregate3Call::abi_decode_returns(&result)?;

    let balances = results
        .iter()
        .zip(token_addresses.iter())
        .filter_map(|(res, &addr)| {
            if !res.success || res.returnData.len() < 32 {
                return None;
            }
            let amount = U256::from_be_slice(&res.returnData[..32]);
            Some((addr, amount))
        })
        .collect();

    Ok(balances)
}
