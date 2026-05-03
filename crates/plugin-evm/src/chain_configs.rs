use chain_core::types::ChainId;

#[derive(Debug, Clone)]
pub struct EvmChainConfig {
    pub chain_id: ChainId,
    pub name: &'static str,
    pub native_symbol: &'static str,
    pub native_decimals: u8,
    pub native_coingecko_id: &'static str,
    pub rpc_urls: Vec<String>,
    /// Multicall3 contract address (deployed at same address on all major EVM chains).
    pub multicall3: &'static str,
}

/// Well-known EVM chains. RPCs use public endpoints as defaults;
/// users should configure Alchemy/Infura URLs via environment.
pub static EVM_CHAINS: &[(&str, EvmChainConfig)] = &[];

pub fn default_chains() -> Vec<EvmChainConfig> {
    vec![
        EvmChainConfig {
            chain_id: ChainId::evm(1),
            name: "Ethereum",
            native_symbol: "ETH",
            native_decimals: 18,
            native_coingecko_id: "ethereum",
            rpc_urls: vec![
                std::env::var("ETH_RPC_URL")
                    .unwrap_or_else(|_| "https://eth.llamarpc.com".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
        EvmChainConfig {
            chain_id: ChainId::evm(42161),
            name: "Arbitrum One",
            native_symbol: "ETH",
            native_decimals: 18,
            native_coingecko_id: "ethereum",
            rpc_urls: vec![
                std::env::var("ARB_RPC_URL")
                    .unwrap_or_else(|_| "https://arb1.arbitrum.io/rpc".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
        EvmChainConfig {
            chain_id: ChainId::evm(10),
            name: "Optimism",
            native_symbol: "ETH",
            native_decimals: 18,
            native_coingecko_id: "ethereum",
            rpc_urls: vec![
                std::env::var("OP_RPC_URL")
                    .unwrap_or_else(|_| "https://mainnet.optimism.io".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
        EvmChainConfig {
            chain_id: ChainId::evm(8453),
            name: "Base",
            native_symbol: "ETH",
            native_decimals: 18,
            native_coingecko_id: "ethereum",
            rpc_urls: vec![
                std::env::var("BASE_RPC_URL")
                    .unwrap_or_else(|_| "https://mainnet.base.org".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
        EvmChainConfig {
            chain_id: ChainId::evm(56),
            name: "BNB Smart Chain",
            native_symbol: "BNB",
            native_decimals: 18,
            native_coingecko_id: "binancecoin",
            rpc_urls: vec![
                std::env::var("BSC_RPC_URL")
                    .unwrap_or_else(|_| "https://bsc-dataseed.binance.org".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
        EvmChainConfig {
            chain_id: ChainId::evm(137),
            name: "Polygon",
            native_symbol: "POL",
            native_decimals: 18,
            native_coingecko_id: "matic-network",
            rpc_urls: vec![
                std::env::var("POLYGON_RPC_URL")
                    .unwrap_or_else(|_| "https://polygon-rpc.com".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
        EvmChainConfig {
            chain_id: ChainId::evm(43114),
            name: "Avalanche C-Chain",
            native_symbol: "AVAX",
            native_decimals: 18,
            native_coingecko_id: "avalanche-2",
            rpc_urls: vec![
                std::env::var("AVAX_RPC_URL")
                    .unwrap_or_else(|_| "https://api.avax.network/ext/bc/C/rpc".into()),
            ],
            multicall3: "0xcA11bde05977b3631167028862bE2a173976CA11",
        },
    ]
}
