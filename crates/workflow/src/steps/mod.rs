pub mod approve;
pub mod bridge;
pub mod cex_withdraw;
pub mod gas_fund;
pub mod swap;
pub mod transfer;

use serde::{Deserialize, Serialize};

/// Status of a workflow step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Ready,
    Signing,
    Broadcasting,
    Confirming,
    Done,
    Failed,
    Skipped,
}

/// Type tag for a workflow step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepType {
    Approve,
    Swap,
    Bridge,
    Transfer,
    CexWithdraw,
    GasFund,
}

impl std::fmt::Display for StepType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Approve => "approve",
            Self::Swap => "swap",
            Self::Bridge => "bridge",
            Self::Transfer => "transfer",
            Self::CexWithdraw => "cex_withdraw",
            Self::GasFund => "gas_fund",
        };
        write!(f, "{s}")
    }
}
