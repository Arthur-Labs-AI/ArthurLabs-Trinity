//! M05-P1b-B: dormant canonical journal codec and typed effect reducer.
//!
//! Transport-independent, event-level journal support. This module compiles
//! into normal production builds but is NOT invoked by any existing
//! production write path: schema stays v9 and the private transaction kernel
//! is dormant. No Tauri command creates a journal context. Activation belongs to a later
//! task that integrates every authoritative writer.
//!
//! Layout:
//!
//! - `codec`: closed operation vocabulary, RFC 8785 canonical bytes and
//!   domain-separated SHA-256 integrity.
//! - `reducer`: typed reduction of observed SQL row effects into logical
//!   operations using a native-owned final-state projection.
//!
//! Privacy: event bodies never enter logs. All fallible entry points return
//! typed errors; panics are never used for validation.

mod anchor;
mod choke;
pub mod codec;
pub mod reducer;

#[cfg(all(
    any(windows, target_os = "android"),
    any(test, all(target_os = "android", feature = "android-identity-tests"))
))]
pub(crate) mod cross_device_qualification;
pub(super) mod g3;
pub(super) mod import_view;
mod sql_effects;
mod status;
mod storage;
mod stream;
pub use status::{JournalState, PairingState, RecoveryReason, SyncStatus};
// Dormant until the migration activates the journal at startup (P6).
#[allow(unused_imports)]
pub(in crate::storage) use choke::{JournalFailure, JournalSlot, JournaledError, WriteScope};
pub(in crate::storage) use storage::Limits;
#[cfg(test)]
pub(crate) mod sync_fixtures;
#[cfg(all(
    any(windows, target_os = "android"),
    any(test, all(target_os = "android", feature = "android-identity-tests"))
))]
pub(crate) mod tls_qualification;
mod writers;

#[cfg(test)]
mod anchor_policy_tests;
#[cfg(test)]
mod choke_tests;
#[cfg(test)]
mod peer_sync_tests;
#[cfg(test)]
mod privacy_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod routed_writes_tests;
#[cfg(test)]
mod routing_guard_tests;

#[cfg(test)]
mod observer_triggers_tests;
#[cfg(test)]
mod quota_totals_tests;

#[cfg(test)]
mod scale_bench;

#[cfg(test)]
mod fault_io;

#[cfg(test)]
mod writer_tests;

#[cfg(test)]
mod storage_tests;

#[cfg(test)]
mod storage_fault_tests;

#[cfg(test)]
mod tests;

/// Names of the generated quota triggers (7 counted tables x insert/update/delete).
#[cfg(test)]
pub(super) fn quota_trigger_names() -> std::collections::BTreeSet<String> {
    quota_totals_tests::TABLES
        .iter()
        .flat_map(|t| ["ai", "au", "ad"].map(|s| format!("sync_quota_{t}_{s}")))
        .collect()
}
