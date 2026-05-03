//! In-memory software signer for development and testing only.
//! Never use in production — keys are held unencrypted in process memory.

use anyhow::{Context, Result};
use chain_core::types::{SignedTx, UnsignedTx};

pub struct SoftwareSigner {
    /// Raw 32-byte private key.
    private_key: [u8; 32],
}

impl SoftwareSigner {
    pub fn from_hex(hex_key: &str) -> Result<Self> {
        let bytes = hex::decode(hex_key.trim_start_matches("0x"))
            .context("invalid hex private key")?;
        let private_key: [u8; 32] = bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("private key must be exactly 32 bytes"))?;
        Ok(Self { private_key })
    }

    pub async fn sign(&self, tx: &UnsignedTx) -> Result<SignedTx> {
        use alloy::signers::local::PrivateKeySigner;
        use alloy::signers::Signer as AlloySigner;

        let signer = PrivateKeySigner::from_bytes(
            &alloy::primitives::B256::from_slice(&self.private_key),
        )
        .context("invalid private key")?;

        // For EVM: sign the raw transaction bytes.
        let sig = signer
            .sign_message(&tx.bytes)
            .await
            .context("sign_message failed")?;

        let mut signed_bytes = tx.bytes.clone();
        signed_bytes.extend_from_slice(&sig.as_bytes());

        Ok(SignedTx {
            chain_id: tx.chain_id.clone(),
            bytes: signed_bytes,
        })
    }
}

impl Drop for SoftwareSigner {
    fn drop(&mut self) {
        // Zero out key material on drop.
        self.private_key.fill(0);
    }
}
