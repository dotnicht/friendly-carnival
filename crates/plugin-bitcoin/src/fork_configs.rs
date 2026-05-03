use chain_core::types::ChainId;

#[derive(Debug, Clone)]
pub struct BitcoinForkConfig {
    pub chain_id: ChainId,
    pub name: &'static str,
    pub ticker: &'static str,
    pub coingecko_id: &'static str,
    pub decimals: u8,
    /// Electrum server URL (SSL).
    pub electrum_url: String,
}

pub fn default_forks() -> Vec<BitcoinForkConfig> {
    vec![
        BitcoinForkConfig {
            chain_id: ChainId::named("bitcoin"),
            name: "Bitcoin",
            ticker: "BTC",
            coingecko_id: "bitcoin",
            decimals: 8,
            electrum_url: std::env::var("BTC_ELECTRUM_URL")
                .unwrap_or_else(|_| "ssl://electrum.blockstream.info:50002".into()),
        },
        BitcoinForkConfig {
            chain_id: ChainId::named("litecoin"),
            name: "Litecoin",
            ticker: "LTC",
            coingecko_id: "litecoin",
            decimals: 8,
            electrum_url: std::env::var("LTC_ELECTRUM_URL")
                .unwrap_or_else(|_| "ssl://electrum-ltc.bysh.me:50002".into()),
        },
        BitcoinForkConfig {
            chain_id: ChainId::named("dogecoin"),
            name: "Dogecoin",
            ticker: "DOGE",
            coingecko_id: "dogecoin",
            decimals: 8,
            electrum_url: std::env::var("DOGE_ELECTRUM_URL")
                .unwrap_or_else(|_| "ssl://electrum.dogechain.info:50002".into()),
        },
        BitcoinForkConfig {
            chain_id: ChainId::named("bitcoin-cash"),
            name: "Bitcoin Cash",
            ticker: "BCH",
            coingecko_id: "bitcoin-cash",
            decimals: 8,
            electrum_url: std::env::var("BCH_ELECTRUM_URL")
                .unwrap_or_else(|_| "ssl://electroncash.dk:50002".into()),
        },
    ]
}
