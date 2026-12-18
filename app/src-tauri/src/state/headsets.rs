//! The paired headset, from the server's protected credential store.

use serde::Serialize;
use unlink_server::trust::{open_raw_store, SecretStore, Slot, TrustStore};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Headset {
    /// Short, non-secret identifier (first bytes of the certificate fingerprint).
    pub id: String,
    pub name: String,
    pub paired_at_ms: u64,
    pub connected: bool,
}

fn store() -> Result<TrustStore, String> {
    open_raw_store(Slot::Trust)
        .map(TrustStore)
        .map_err(|e| e.to_string())
}

/// The stored pairing, if any. A storage problem is an error, never "not paired".
pub fn paired() -> Result<Option<Headset>, String> {
    Ok(store()?
        .load()
        .map_err(|e| e.to_string())?
        .map(|r| Headset {
            id: r.short_fingerprint(),
            name: "Meta Quest".into(),
            paired_at_ms: r.paired_at_unix.saturating_mul(1000),
            connected: false,
        }))
}

pub fn forget() -> Result<bool, String> {
    store()?.delete().map_err(|e| e.to_string())
}
