use anyhow::{Context, Result};
use chain_core::types::{SignedTx, UnsignedTx};
use cryptoki::{
    context::{CInitializeArgs, Pkcs11},
    mechanism::Mechanism,
    object::{Attribute, AttributeType, ObjectClass},
    session::UserType,
    types::AuthPin,
};
use std::path::PathBuf;

pub struct HsmSigner {
    ctx: Pkcs11,
    token_label: String,
    user_pin: String,
    key_label: String,
}

impl HsmSigner {
    pub fn new(
        pkcs11_lib: String,
        token_label: String,
        user_pin: String,
        key_label: String,
    ) -> Result<Self> {
        let ctx = Pkcs11::new(PathBuf::from(&pkcs11_lib))
            .context("failed to load PKCS#11 library")?;
        ctx.initialize(CInitializeArgs::OsThreads)
            .context("PKCS#11 initialize failed")?;

        Ok(Self {
            ctx,
            token_label,
            user_pin,
            key_label,
        })
    }

    pub async fn sign(&self, tx: &UnsignedTx) -> Result<SignedTx> {
        // Find the slot with our token label.
        let slots = self
            .ctx
            .get_slots_with_token()
            .context("get_slots_with_token")?;

        let slot = slots
            .into_iter()
            .find(|&slot| {
                self.ctx
                    .get_token_info(slot)
                    .ok()
                    .map(|info| info.label().trim() == self.token_label.trim())
                    .unwrap_or(false)
            })
            .context("HSM token not found — is the device connected?")?;

        let session = self
            .ctx
            .open_ro_session(slot)
            .context("open_ro_session")?;

        session
            .login(UserType::User, Some(&AuthPin::new(self.user_pin.clone())))
            .context("HSM login failed — check PIN")?;

        // Find the private key by label.
        let key_attrs = vec![
            Attribute::Class(ObjectClass::PRIVATE_KEY),
            Attribute::Label(self.key_label.as_bytes().to_vec()),
        ];
        let keys = session
            .find_objects(&key_attrs)
            .context("find private key objects")?;

        let key_handle = keys
            .into_iter()
            .next()
            .context("private key not found in HSM — check key label")?;

        // Keccak-256 hash of the transaction bytes for ECDSA signing.
        let digest = keccak256(&tx.bytes);

        // Sign: ECDSA with P-256 (or the key's native curve).
        // The exact mechanism depends on the key type stored in the HSM.
        let signature = session
            .sign(&Mechanism::Ecdsa, key_handle, &digest)
            .context("HSM sign operation failed")?;

        Ok(SignedTx {
            chain_id: tx.chain_id.clone(),
            bytes: signature,
        })
    }
}

fn keccak256(data: &[u8]) -> Vec<u8> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    // Placeholder: real implementation uses alloy::primitives::keccak256
    // which is available as a free function. We call it via alloy here
    // to avoid a separate keccak crate dependency.
    let hash = alloy::primitives::keccak256(data);
    hash.to_vec()
}
