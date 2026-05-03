use serde::{Deserialize, Serialize};

/// Unique identifier for a chain. EVM chains use their numeric chain ID as string.
/// Non-EVM: "solana", "bitcoin", "litecoin", "dogecoin", "ton", etc.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChainId(pub String);

impl ChainId {
    pub fn evm(id: u64) -> Self {
        Self(id.to_string())
    }

    pub fn named(name: &str) -> Self {
        Self(name.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn as_evm_chain_id(&self) -> Option<u64> {
        self.0.parse().ok()
    }
}

impl std::fmt::Display for ChainId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Blockchain address — stored as a string to be chain-agnostic.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Address(pub String);

impl Address {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Token address on a specific chain. Zero address = native token.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TokenAddress(pub String);

impl TokenAddress {
    pub const NATIVE: &'static str = "0x0000000000000000000000000000000000000000";

    pub fn native() -> Self {
        Self(Self::NATIVE.to_owned())
    }

    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn is_native(&self) -> bool {
        self.0 == Self::NATIVE || self.0.to_lowercase() == "native"
    }
}

/// A token balance on a specific chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenBalance {
    pub chain_id: ChainId,
    pub token_address: TokenAddress,
    pub token_symbol: String,
    pub token_decimals: u8,
    /// Raw amount as a string to preserve precision (wei / lamports / satoshis etc.)
    pub raw_amount: String,
    /// USD value at time of query. None if price unavailable.
    pub usd_value: Option<f64>,
}

impl TokenBalance {
    pub fn amount_f64(&self) -> f64 {
        let raw: u128 = self.raw_amount.parse().unwrap_or(0);
        raw as f64 / 10f64.powi(self.token_decimals as i32)
    }
}

/// A transaction hash.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxHash(pub String);

impl TxHash {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for TxHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// An unsigned transaction — chain-specific bytes plus metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnsignedTx {
    pub chain_id: ChainId,
    /// Serialized transaction bytes (RLP for EVM, etc.)
    pub bytes: Vec<u8>,
    /// Human-readable description for signing prompts.
    pub description: String,
    /// Gas/fee estimate in native token raw units.
    pub estimated_fee_raw: Option<String>,
}

/// A signed transaction ready to broadcast.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedTx {
    pub chain_id: ChainId,
    pub bytes: Vec<u8>,
}

/// Transaction receipt after confirmation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxReceipt {
    pub tx_hash: TxHash,
    pub chain_id: ChainId,
    pub block_number: u64,
    pub success: bool,
    pub gas_used: Option<u64>,
}

/// Gas estimate for a transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasEstimate {
    /// Gas units (EVM) or compute units (Solana) etc.
    pub units: u64,
    /// Price per unit in the native token's smallest denomination.
    pub unit_price_raw: String,
    /// Total fee = units * unit_price.
    pub total_fee_raw: String,
    pub total_fee_usd: Option<f64>,
}

/// Parameters to build a transfer or swap transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxRequest {
    pub chain_id: ChainId,
    pub from: Address,
    pub to: Address,
    pub token: TokenAddress,
    /// Amount in raw units.
    pub amount_raw: String,
    pub data: Option<Vec<u8>>,
}
