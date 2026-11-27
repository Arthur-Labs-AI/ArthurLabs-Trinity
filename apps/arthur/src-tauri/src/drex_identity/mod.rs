//! Drex provider for matching newly captured claims to existing ideas in Thought Evolution.
//! The asynchronous adapter submits bounded, same-project requests before the deterministic identity resolver runs.
pub mod client;
pub mod protocol;
pub mod provider;
pub mod transport;

#[cfg(test)]
mod architecture_tests;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub use client::{Diagnostics, DrexClient, RetryPolicy};
#[allow(unused_imports)]
#[allow(unused_imports)]
pub use provider::{resolver_policy, DrexIdentityProvider, DrexLimits};
#[allow(unused_imports)]
pub use transport::{DrexTransport, RawResponse, ReqwestTransport, TransportError};

use crate::identity::ClassifierFailure;

/// The only endpoint ever called.
pub const DREX_ENDPOINT: &str = "https://console.nace.ai/v1/systemone";
/// The pinned model. Never substituted: not by `drex-latest`, not by whatever the provider answers with.
pub const DREX_MODEL: &str = "drex-max-v1.2";
/// Bump when the provider, purpose or disclosure changes; prior grants never carry over.
pub const DISCLOSURE_VERSION: &str = "drex-identity-v1";
pub const DISCLOSURE_POINTS: &[&str] = &[
    "To decide whether a new note updates an existing idea, Arthur sends Drex (NaceAI) the new claim’s title, text and supporting quote, plus the titles and text of up to four candidate ideas from the same project.",
    "Drex processes the request in the cloud. A saved Drex key or permission for Automatic Connections does not grant permission for this feature.",
    "Turning off Thought Evolution or withdrawing permission stops future requests. It does not delete anything the provider may already hold.",
];

/// FNV-1a over the disclosure points: pins the text to `DISCLOSURE_VERSION`.
#[cfg(test)]
pub fn disclosure_checksum() -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in DISCLOSURE_POINTS.join("\n").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Drex Max v1.2 bills for input tokens. Used for accounting estimates, not for billing.
pub const PRICE_PER_INPUT_TOKEN_USD: f64 = 0.03 / 1_000_000.0;

/// Why a DREX call produced no usable classification. `Display`/`Debug` print a fixed code and nothing else: no claim or candidate text,
/// no key, no header, no provider payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrexError {
    // refused before any request
    Disabled,
    NoConsent,
    NoCredential,
    CrossProject,
    TooManyCandidates,
    InputTooLarge,
    Cancelled,
    BudgetExceeded,
    // transport and provider
    Timeout,
    Network,
    Auth,
    Rejected,
    RateLimited,
    Overloaded,
    Server,
    UnexpectedStatus,
    ResponseTooLarge,
    /// The last retryable failure persisted through every attempt.
    RetriesExhausted(&'static str),
    // answer validation (never retried: a wrong answer is not a transport failure)
    UnexpectedModel,
    Malformed(&'static str),
}

impl DrexError {
    pub fn code(&self) -> &'static str {
        match self {
            DrexError::Disabled => "disabled",
            DrexError::NoConsent => "no_consent",
            DrexError::NoCredential => "no_credential",
            DrexError::CrossProject => "cross_project",
            DrexError::TooManyCandidates => "too_many_candidates",
            DrexError::InputTooLarge => "input_too_large",
            DrexError::Cancelled => "cancelled",
            DrexError::BudgetExceeded => "budget_exceeded",
            DrexError::Timeout => "timeout",
            DrexError::Network => "network",
            DrexError::Auth => "auth",
            DrexError::Rejected => "rejected",
            DrexError::RateLimited => "rate_limited",
            DrexError::Overloaded => "overloaded",
            DrexError::Server => "server",
            DrexError::UnexpectedStatus => "unexpected_status",
            DrexError::ResponseTooLarge => "response_too_large",
            DrexError::RetriesExhausted(_) => "retries_exhausted",
            DrexError::UnexpectedModel => "unexpected_model",
            DrexError::Malformed(_) => "malformed",
        }
    }

    /// Transport-level conditions worth another attempt. A disagreeing or malformed answer is NEVER retried.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            DrexError::Timeout
                | DrexError::Network
                | DrexError::RateLimited
                | DrexError::Overloaded
                | DrexError::Server
        )
    }

    /// The coarse reason the identity pipeline records (`classifier_failed`). The precise code stays in `Diagnostics`.
    pub fn to_classifier_failure(self) -> ClassifierFailure {
        match self {
            DrexError::Timeout | DrexError::RetriesExhausted("timeout") => {
                ClassifierFailure::Timeout
            }
            DrexError::Network
            | DrexError::RateLimited
            | DrexError::Overloaded
            | DrexError::Server
            | DrexError::RetriesExhausted(_) => ClassifierFailure::Network,
            DrexError::UnexpectedModel
            | DrexError::Malformed(_)
            | DrexError::ResponseTooLarge
            | DrexError::UnexpectedStatus => ClassifierFailure::Unreadable,
            _ => ClassifierFailure::Unavailable,
        }
    }
}

impl std::fmt::Display for DrexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DrexError::RetriesExhausted(last) => write!(f, "retries_exhausted({last})"),
            DrexError::Malformed(reason) => write!(f, "malformed({reason})"),
            other => f.write_str(other.code()),
        }
    }
}

impl std::error::Error for DrexError {}
