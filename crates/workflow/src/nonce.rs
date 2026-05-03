use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Per-(chain_id, address) nonce tracker for concurrent transaction submission.
#[derive(Default)]
pub struct NonceTracker {
    inner: Mutex<HashMap<(String, String), Arc<AtomicU64>>>,
}

impl NonceTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Initialize a nonce for a wallet on a chain. Call once before starting the workflow.
    pub async fn init(&self, chain_id: &str, address: &str, nonce: u64) {
        let mut map = self.inner.lock().await;
        map.insert(
            (chain_id.to_owned(), address.to_lowercase()),
            Arc::new(AtomicU64::new(nonce)),
        );
    }

    /// Get and atomically increment the nonce. Returns the nonce to use for the next tx.
    pub async fn next_nonce(&self, chain_id: &str, address: &str) -> u64 {
        let map = self.inner.lock().await;
        if let Some(counter) = map.get(&(chain_id.to_owned(), address.to_lowercase())) {
            counter.fetch_add(1, Ordering::SeqCst)
        } else {
            // Nonce not initialized — caller should call init() first.
            tracing::warn!(
                "NonceTracker: nonce not initialized for {address} on {chain_id}, using 0"
            );
            0
        }
    }

    /// Decrement nonce after a broadcast failure (best-effort).
    pub async fn decrement(&self, chain_id: &str, address: &str) {
        let map = self.inner.lock().await;
        if let Some(counter) = map.get(&(chain_id.to_owned(), address.to_lowercase())) {
            counter.fetch_sub(1, Ordering::SeqCst);
        }
    }
}
