use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChainError {
    #[error("RPC error: {0}")]
    Rpc(String),

    #[error("transaction reverted: {0}")]
    Reverted(String),

    #[error("insufficient balance: need {needed}, have {have}")]
    InsufficientBalance { needed: String, have: String },

    #[error("nonce collision on chain {chain_id}, address {address}")]
    NonceCollision { chain_id: String, address: String },

    #[error("unsupported operation on {chain_id}: {reason}")]
    Unsupported { chain_id: String, reason: String },

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("connection error: {0}")]
    Connection(String),

    #[error("{0}")]
    Other(#[from] anyhow::Error),
}

pub type ChainResult<T> = Result<T, ChainError>;
