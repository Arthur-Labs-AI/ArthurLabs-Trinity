//! The DREX identity provider: consent and credential gates, three shuffled-order runs per claim, per-capture budget, typed failures.
//!
//! It implements `AsyncIdentityClassifier`, the narrow async boundary in `distillation::evolution`. That pipeline fetches every
//! claim's result here FIRST (no database lock held), then hands the finished results to the unchanged synchronous resolver through
//! `Prefetched`. So no runtime is nested, nothing blocks while a request is in flight, and the deterministic gates never see HTTP.
//!
//! Gates, checked before any request and again between runs: Automatic Thought Evolution ON, Drex consent for the current
//! disclosure, a Drex credential. An API key alone is never consent. The pipeline additionally re-checks `still_allowed` after the
//! wait and once more inside the commit transaction.

use std::sync::Arc;

use super::client::{Budget, Diagnostics, DrexClient};
use super::protocol::{build_run, parse_run, Mapping};
use super::{DrexError, DREX_MODEL};
use crate::async_util::BoxFuture;
use crate::distillation::evolution::{AsyncIdentityClassifier, EvolutionSettings};
use crate::identity::{Candidate, Claim, ClassifierFailure, ClassifierOutput, ResolverPolicy};
use crate::providers::credentials::{ApiKey, CredentialSource};
use crate::synthesis::authorization::ProviderAuthorization;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrexLimits {
    /// Independent readings per claim. All must agree (the resolver requires unanimity); not independent verification.
    pub runs: usize,
    /// Requests one capture may spend, retries included.
    pub max_requests_per_capture: u64,
}

impl Default for DrexLimits {
    fn default() -> Self {
        Self {
            runs: 3,
            max_requests_per_capture: 24,
        }
    }
}

pub struct DrexIdentityProvider {
    client: DrexClient,
    credential: Arc<dyn CredentialSource>,
    consent: Arc<ProviderAuthorization>,
    settings: Arc<EvolutionSettings>,
    mapping: Mapping,
    limits: DrexLimits,
}

impl std::fmt::Debug for DrexIdentityProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DrexIdentityProvider(<redacted>)")
    }
}

/// The resolver policy that accepts exactly the pinned model. Thresholds are the unvalidated placeholders of `ResolverPolicy::default`;
/// they are NOT production-calibrated (see the module docs of `drex_identity`).
pub fn resolver_policy() -> ResolverPolicy {
    ResolverPolicy {
        accepted_models: vec![DREX_MODEL.to_string()],
        ..ResolverPolicy::default()
    }
}

impl DrexIdentityProvider {
    pub fn new(
        client: DrexClient,
        credential: Arc<dyn CredentialSource>,
        consent: Arc<ProviderAuthorization>,
        settings: Arc<EvolutionSettings>,
    ) -> Self {
        Self {
            client,
            credential,
            consent,
            settings,
            mapping: Mapping::default(),
            limits: DrexLimits::default(),
        }
    }

    pub fn with_limits(mut self, limits: DrexLimits) -> Self {
        self.limits = limits;
        self
    }

    pub fn diagnostics(&self) -> Diagnostics {
        self.client.diagnostics()
    }

    pub fn cancel(&self) {
        self.client.cancel();
    }

    /// Evolution switched on AND consent for the current disclosure. Cheap and lock-free: safe to call inside a database transaction.
    pub fn still_allowed(&self) -> bool {
        self.settings.enabled() && self.consent.granted()
    }

    /// The closure the pipeline re-checks before and after the wait and inside the commit.
    pub fn gate(self: &Arc<Self>) -> Arc<dyn Fn() -> bool + Send + Sync> {
        let provider = self.clone();
        Arc::new(move || provider.still_allowed())
    }

    fn preflight(&self) -> Result<ApiKey, DrexError> {
        if !self.settings.enabled() {
            return Err(DrexError::Disabled);
        }
        if !self.consent.granted() {
            return Err(DrexError::NoConsent);
        }
        self.credential.api_key().ok_or(DrexError::NoCredential)
    }

    async fn classify_one(
        &self,
        claim: &Claim,
        candidates: &[Candidate],
        budget: &Budget,
    ) -> Result<ClassifierOutput, DrexError> {
        let ids: Vec<String> = candidates.iter().map(|c| c.object_id.clone()).collect();
        let mut runs = Vec::with_capacity(self.limits.runs);
        for run in 0..self.limits.runs {
            // revoked or switched off between runs: stop now, send nothing more
            if !self.still_allowed() {
                return Err(if self.settings.enabled() {
                    DrexError::NoConsent
                } else {
                    DrexError::Disabled
                });
            }
            let plan = build_run(claim, candidates, run)?;
            let text = self
                .client
                .send(|| self.preflight(), &plan.body, budget)
                .await?;
            let parsed = match parse_run(&plan, &ids, &text, &self.mapping) {
                Ok(parsed) => parsed,
                Err(error) => {
                    self.client.meter().fail(error.code());
                    return Err(error);
                }
            };
            let estimated = (plan.body.chars().count() as u64).div_ceil(4);
            self.client.meter().usage(
                parsed.usage.map(|u| u.input_tokens),
                parsed.usage.map(|u| u.output_tokens),
                estimated,
            );
            runs.push(parsed.signals);
        }
        Ok(ClassifierOutput {
            model_id: DREX_MODEL.to_string(),
            runs,
        })
    }
}

impl AsyncIdentityClassifier for DrexIdentityProvider {
    fn classify_capture<'a>(
        &'a self,
        items: &'a [(Claim, Vec<Candidate>)],
    ) -> BoxFuture<'a, Vec<Result<ClassifierOutput, ClassifierFailure>>> {
        Box::pin(async move {
            // one gate for the whole capture: nothing is sent unless every precondition holds
            if let Err(error) = self.preflight() {
                self.client.meter().fail(error.code());
                return items
                    .iter()
                    .map(|_| Err(error.to_classifier_failure()))
                    .collect();
            }
            let budget = Budget::new(self.limits.max_requests_per_capture);
            let mut results = Vec::with_capacity(items.len());
            // A failure that will repeat for the next claim (bad key, exhausted retries, budget, cancel, withdrawn permission) stops the
            // capture: the remaining claims are not sent, so a struggling provider is never hammered.
            let mut stopped: Option<DrexError> = None;
            for (claim, candidates) in items {
                if let Some(error) = stopped {
                    results.push(Err(error.to_classifier_failure()));
                    continue;
                }
                let result = if candidates.is_empty() {
                    Err(DrexError::Malformed("no candidates"))
                } else {
                    self.classify_one(claim, candidates, &budget).await
                };
                if let Err(error) = &result {
                    if matches!(
                        error,
                        DrexError::Auth
                            | DrexError::RetriesExhausted(_)
                            | DrexError::BudgetExceeded
                            | DrexError::Cancelled
                            | DrexError::Disabled
                            | DrexError::NoConsent
                            | DrexError::NoCredential
                            | DrexError::RateLimited
                            | DrexError::Overloaded
                    ) {
                        stopped = Some(*error);
                    }
                }
                results.push(result.map_err(|error| error.to_classifier_failure()));
            }
            results
        })
    }
}
