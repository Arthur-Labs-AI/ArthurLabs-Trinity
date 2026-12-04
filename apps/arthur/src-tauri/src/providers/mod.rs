//! Shared plumbing for cloud providers (speech-to-text, distillation, embeddings, answers).
//!
//! Provider-specific request and response handling lives in its own module
//! (`stt`, `distillation`); this module holds what they share: which providers and capabilities exist (`registry`), where
//! credentials are kept (`secrets`, `android_keystore`), the semantic operations the UI may ask for (`ai`), and the HTTP client.

pub mod ai;
pub mod ai_config;
#[cfg(target_os = "android")]
pub mod android_keystore;
pub mod answer;
pub mod chat;
pub mod credentials;
pub mod embed;
pub mod graph_embedding;
#[cfg(all(target_os = "macos", feature = "bundled-models"))]
pub(crate) mod graph_embeddings_bundled;
#[allow(dead_code)]
pub(crate) mod graph_embeddings_http;
#[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
pub(crate) mod graph_embeddings_local;
pub mod http;
pub mod probe;
pub mod registry;
pub mod secrets;

#[allow(dead_code)]
pub(crate) mod graph_semantic;

#[allow(dead_code)] // Native adapter remains unwired to product scheduling.
pub(crate) mod graph_drex;

#[cfg(all(test, unix))]
mod graph_smoke;

pub(crate) mod graph_app;
mod graph_extraction_wire;
mod graph_luna_wire;
mod graph_scr;
mod graph_verifier_wire;

#[cfg(test)]
mod graph_cg25_qual_tests;
#[cfg(test)]
mod graph_luna_eval_tests;
#[cfg(test)]
mod graph_phase0c_tests;
