pub(crate) mod bootstrap_store;
mod bootstrap_trace;
pub mod capture_store;
#[cfg(any(windows, target_os = "macos", target_os = "ios"))]
pub(crate) mod device_identity_store;
#[cfg(target_os = "android")]
#[path = "android_device_identity_store.rs"]
pub(crate) mod device_identity_store;
pub(crate) mod enrollment_store;
pub mod evidence_store;
#[cfg(test)]
mod evidence_store_tests;
#[allow(dead_code)] // Claim processing is injected by authorized native consumers.
pub(crate) mod graph_v2_claims;
#[allow(dead_code)]
pub(crate) mod graph_v2_index;
pub(crate) mod graph_v2_store;
#[cfg(test)]
mod graph_v2_tests;
pub mod identity_store;
#[cfg(test)]
mod identity_store_tests;
pub mod integration_store;
/// M05-P1b-B dormant journal codec and reducer. Compiled into production
/// builds but invoked by no production write path; schema stays v9.
pub mod journal;
pub mod knowledge_store;
#[cfg(test)]
mod layering_tests;
pub mod lineage_store;
#[cfg(test)]
mod m05_v10_tests;
pub mod migrations;
pub mod organization_store;
pub(crate) mod ownership;
pub(crate) mod pairing_ceremony;
#[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
pub(crate) mod pairing_endpoint;
#[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
pub(crate) mod peer_link;
pub mod project_store;
pub mod proposal_store;
#[cfg(test)]
mod proposal_store_tests;
pub mod recall_store;
mod registry_verification;
pub mod relation_store;
#[cfg(test)]
mod revision_cas_tests;
#[cfg(all(target_os = "android", feature = "android-identity-tests"))]
mod security_android_instrumentation;
#[cfg(test)]
mod security_pairing_ceremony_tests;
#[cfg(test)]
mod security_pairing_endpoint_tests;
#[cfg(test)]
mod security_pairing_service_tests;
#[cfg(any(test, all(target_os = "android", feature = "android-identity-tests")))]
pub(crate) mod security_pairing_tests;
#[cfg(test)]
mod security_peer_link_tests;
#[cfg(any(test, all(target_os = "android", feature = "android-identity-tests")))]
pub(crate) mod security_tls_tests;
pub(crate) mod signed_import;
#[cfg(test)]
#[cfg(windows)]
mod signed_sync_tests;
pub mod summary_store;
pub(crate) mod sync_store;
pub(crate) mod tls_identity;

#[allow(dead_code)]
pub(crate) mod graph_v2_classification;

pub(crate) mod graph_v2_verification;

pub(crate) mod graph_diagnostic_spend;
#[cfg(all(test, unix))]
pub(crate) mod graph_standing_spend;
pub(crate) mod graph_v25_reasoner;
pub(crate) mod graph_v25_scoped;
pub(crate) mod graph_v2_app;
pub(crate) mod graph_v2_evolution;
#[cfg(test)]
pub(crate) mod readonly_inspection;

#[cfg(test)]
mod arthurlabs_playground;
