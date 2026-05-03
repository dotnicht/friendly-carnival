use anyhow::Result;
use chain_core::types::{SignedTx, UnsignedTx};

/// Configuration for instantiating a signer.
#[derive(Debug, Clone)]
pub enum SignerConfig {
    /// Hardware Security Module via PKCS#11.
    Hsm {
        /// Path to the PKCS#11 .so library (e.g. "/usr/lib/softhsm/libsofthsm2.so").
        pkcs11_lib: String,
        /// Token label to use.
        token_label: String,
        /// PIN / user password.
        user_pin: String,
        /// Key label or ID within the token.
        key_label: String,
    },
    /// In-memory software signer for development and testing only.
    Software {
        /// Hex-encoded private key (32 bytes).
        private_key_hex: String,
    },
}

/// A signer that can sign unsigned transactions.
pub enum Signer {
    Hsm(crate::hsm::HsmSigner),
    Software(crate::software::SoftwareSigner),
}

impl Signer {
    pub fn from_config(config: SignerConfig) -> Result<Self> {
        match config {
            SignerConfig::Hsm {
                pkcs11_lib,
                token_label,
                user_pin,
                key_label,
            } => {
                let signer = crate::hsm::HsmSigner::new(pkcs11_lib, token_label, user_pin, key_label)?;
                Ok(Self::Hsm(signer))
            }
            SignerConfig::Software { private_key_hex } => {
                let signer = crate::software::SoftwareSigner::from_hex(&private_key_hex)?;
                Ok(Self::Software(signer))
            }
        }
    }

    pub async fn sign(&self, tx: &UnsignedTx) -> Result<SignedTx> {
        match self {
            Self::Hsm(s) => s.sign(tx).await,
            Self::Software(s) => s.sign(tx).await,
        }
    }
}
