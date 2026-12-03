//! One-shot aggregate admission, outside the existing per-stage store budgets.
use super::*;
use crate::graph_v2::{embedding, project::EmbeddingIdentity};
use std::sync::Mutex;

#[path = "graph_standing_spend.rs"]
mod standing;
use standing::StandingRun;

pub(super) fn standing_location() -> PathBuf {
    standing::location()
}

pub(super) const CEILING: u64 = 5_000_000;

pub(super) struct Budget(Mutex<Ledger>);
struct Ledger {
    journal: Journal,
    standing: Option<StandingRun>,
    ceiling: u64,
    spent: u64,
    held: Option<u64>,
    halted: Option<&'static str>,
    next: u64,
    case: String,
    arm: Option<Arm>,
}
#[derive(Clone, Copy)]
struct Bound {
    provider: &'static str,
    model: &'static str,
    input: u64,
    output: Option<u64>,
    input_rate: u64,
    output_rate: u64,
}
impl Bound {
    fn cost(self, input: u64, output: u64) -> u128 {
        (u128::from(input) * u128::from(self.input_rate)
            + u128::from(output) * u128::from(self.output_rate))
        .div_ceil(1_000_000)
    }

    fn semantic(d: &Descriptor) -> Result<Self, Failure> {
        Self::semantic_bound(d, false)
    }

    fn semantic_bound(d: &Descriptor, counted: bool) -> Result<Self, Failure> {
        // Use provider-enforced context limits. Chat Completions has no separate
        // server-side input cap and its private framing/schema overhead can vary.
        let (provider, model, input, output, input_rate, output_rate) =
            match (d.provider.as_str(), d.revision.as_deref()) {
                ("drex", Some(graph_drex::MODEL)) => (
                    "drex",
                    graph_drex::MODEL,
                    graph_drex::INPUT_TOKEN_LIMIT,
                    None,
                    30_000,
                    0,
                ),
                ("openai", Some(crate::providers::graph_semantic::LUNA_MODEL))
                    if counted && crate::providers::graph_semantic::exact_luna(d) =>
                {
                    (
                        "openai",
                        crate::providers::graph_semantic::LUNA_MODEL,
                        922_000,
                        Some(4096),
                        crate::providers::graph_semantic::LUNA_STANDARD_INPUT,
                        crate::providers::graph_semantic::LUNA_STANDARD_OUTPUT,
                    )
                }
                ("openai", Some("gpt-4.1-mini-2025-04-14")) => (
                    "openai",
                    "gpt-4.1-mini-2025-04-14",
                    1_047_576,
                    Some(2048),
                    400_000,
                    1_600_000,
                ),
                ("openai", Some("gpt-5.4-mini-2026-03-17")) => (
                    "openai",
                    "gpt-5.4-mini-2026-03-17",
                    400_000,
                    Some(4096),
                    750_000,
                    4_500_000,
                ),
                ("openai", Some("gpt-4.1-2025-04-14")) => (
                    "openai",
                    "gpt-4.1-2025-04-14",
                    1_047_576,
                    Some(4096),
                    2_000_000,
                    8_000_000,
                ),
                _ => return Err(Failure::Unsupported),
            };
        if input_rate != d.input_microusd_per_million
            || output_rate != d.output_microusd_per_million
            || output.is_some_and(|limit| {
                let enforced = u64::from(d.max_output_tokens);
                if counted {
                    enforced == 0 || enforced > limit
                } else {
                    limit != enforced
                }
            })
        {
            return Err(Failure::Unsupported);
        }
        Ok(Self {
            provider,
            model,
            input,
            output: output.map(|_| u64::from(d.max_output_tokens)),
            input_rate,
            output_rate,
        })
    }
}
struct Ticket {
    number: u64,
    stage: &'static str,
    bound: Bound,
}

impl Budget {
    pub(super) fn new(root: &Path) -> Self {
        Self::with_ceiling(root, CEILING)
    }

    pub(super) fn with_ceiling(root: &Path, ceiling: u64) -> Self {
        assert!(ceiling > 0 && ceiling <= CEILING);
        let journal = Journal(
            OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(root.join("spend.jsonl"))
                .expect("create private spend journal"),
        );
        File::open(root).unwrap().sync_all().unwrap();
        File::open(root.parent().unwrap())
            .unwrap()
            .sync_all()
            .unwrap();
        Self(Mutex::new(Ledger {
            journal,
            standing: None,
            ceiling,
            spent: 0,
            held: None,
            halted: None,
            next: 0,
            case: String::new(),
            arm: None,
        }))
    }

    pub(super) fn standing(
        root: &Path,
        id: &str,
        material: &str,
        ceiling: u64,
        scheduled: u64,
    ) -> Result<Self, Failure> {
        let authority = StandingRun::open(&standing_location(), id, material, ceiling, scheduled)?;
        let budget = Self::with_ceiling(root, ceiling);
        budget.0.lock().unwrap().standing = Some(authority);
        Ok(budget)
    }

    // Recover only a completely settled ledger. Callers must acquire the
    // isolated run's one-time continuation marker first.
    pub(super) fn resume_settled(root: &Path, ceiling: u64) -> Self {
        assert!(ceiling > 0 && ceiling <= CEILING);
        let path = root.join("spend.jsonl");
        let bytes = fs::read_to_string(&path).unwrap();
        assert!(bytes.ends_with('\n'));
        let events: Vec<Value> = bytes
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert!(!events.is_empty() && events.len() % 2 == 0);
        let mut spent = 0u64;
        let mut next = 0u64;
        for pair in events.chunks_exact(2) {
            let (reservation, settlement) = (&pair[0], &pair[1]);
            next += 1;
            assert_eq!(reservation["state"], "reserved");
            assert_eq!(settlement["state"], "reconciled");
            assert_eq!(reservation["number"], next);
            assert_eq!(settlement["number"], next);
            assert_eq!(settlement["held_microusd"], 0);
            assert_eq!(reservation["ceiling_microusd"], ceiling);
            assert_eq!(reservation["settled_before_microusd"], spent);
            let reserved = reservation["reserved_microusd"].as_u64().unwrap();
            let charged = settlement["estimated_microusd"].as_u64().unwrap();
            assert!(reserved <= ceiling - spent && charged <= reserved);
            spent += charged;
        }
        let journal = Journal(OpenOptions::new().append(true).open(path).unwrap());
        Self(Mutex::new(Ledger {
            journal,
            standing: None,
            ceiling,
            spent,
            held: None,
            halted: None,
            next,
            case: String::new(),
            arm: None,
        }))
    }

    pub(super) fn remaining(&self) -> u64 {
        let ledger = self.0.lock().unwrap();
        ledger.ceiling - ledger.spent - ledger.held.unwrap_or(0)
    }

    pub(super) fn validate_config(cfg: &Config) {
        for d in [
            &graph_drex::descriptor(),
            &cfg.extraction,
            &cfg.s2,
            &cfg.verification,
        ] {
            assert!(
                Bound::semantic(d).is_ok(),
                "no enforced bound for provider configuration"
            );
        }
        assert_eq!(cfg.embedding.rate, 20_000);
    }

    pub(super) fn validate_counted_descriptor(descriptor: &Descriptor) {
        assert!(Bound::semantic_bound(descriptor, true).is_ok());
    }

    pub(super) fn scope(&self, case: &str, arm: Option<Arm>) {
        let mut ledger = self.0.lock().unwrap();
        assert!(ledger.held.is_none());
        ledger.case = case.into();
        ledger.arm = arm;
    }

    pub(super) fn stop_reason(&self) -> Option<&'static str> {
        let ledger = self.0.lock().unwrap();
        ledger
            .halted
            .or(ledger.held.map(|_| "unsettled_reservation"))
    }

    fn reserve(&self, stage: &'static str, id: &str, bound: Bound) -> Result<Ticket, Failure> {
        let mut ledger = self.0.lock().unwrap();
        if ledger.halted.is_some() || ledger.held.is_some() {
            return Err(Failure::Budget);
        }
        let amount = u64::try_from(bound.cost(bound.input, bound.output.unwrap_or(0)))
            .map_err(|_| Failure::Budget)?;
        let Ledger {
            journal,
            standing,
            ceiling,
            spent,
            held,
            halted,
            next,
            case,
            arm,
        } = &mut *ledger;
        if amount > *ceiling - *spent {
            journal.append(json!({"state":"denied","case":case,"arm":arm,"stage":stage,
                "requested_microusd":amount,"remaining_microusd":*ceiling-*spent}));
            *halted = Some("budget_exhausted");
            return Err(Failure::Budget);
        }
        if let Some(authority) = standing {
            if let Err(reason) = authority.reserve(*next + 1, id, case, stage, bound, amount) {
                journal.append(
                    json!({"state":"standing_denied","case":case,"stage":stage,"reason":reason}),
                );
                *halted = Some("standing_ledger_denied");
                return Err(reason);
            }
        }
        *next += 1;
        journal.append(
            json!({"state":"reserved","number":next,"case":case,"arm":arm,
            "stage":stage,"attempt":id,"provider":bound.provider,"model":bound.model,
            "input_bound":bound.input,"output_bound":bound.output,"reserved_microusd":amount,
            "settled_before_microusd":spent,"ceiling_microusd":*ceiling}),
        );
        *held = Some(amount);
        Ok(Ticket {
            number: *next,
            stage,
            bound,
        })
    }

    fn settle(
        &self,
        ticket: Ticket,
        input: Option<u64>,
        output: Option<u64>,
        failure: Option<String>,
    ) -> bool {
        let mut ledger = self.0.lock().unwrap();
        let reserved = ledger.held.expect("active paid reservation");
        assert_eq!(ledger.next, ticket.number);
        let measured = input.zip(output);
        let estimated = measured.map(|(i, o)| ticket.bound.cost(i, o));
        let valid = measured.is_some_and(|(i, o)| {
            i <= ticket.bound.input && ticket.bound.output.is_none_or(|limit| o <= limit)
        }) && estimated.is_some_and(|cost| cost <= u128::from(reserved));
        let state = if valid {
            "reconciled"
        } else if measured.is_none() {
            "uncertain"
        } else {
            "overrun"
        };
        if let Some(authority) = &mut ledger.standing {
            let charge = if valid {
                estimated.map(|cost| cost as u64)
            } else {
                None
            };
            authority.observe(
                ticket.number,
                input,
                output,
                charge,
                failure.as_deref().or((!valid).then_some(state)),
            );
        }
        ledger.journal.append(json!({"state":state,"number":ticket.number,"stage":ticket.stage,
            "input_tokens":input,"output_tokens":output,"estimated_microusd":estimated,"failure":failure,
            "held_microusd":if valid { 0 } else { reserved }}));
        if valid {
            ledger.spent += estimated.unwrap() as u64;
            ledger.held = None;
        } else {
            ledger.halted = Some(state);
        }
        valid
    }

    pub(super) async fn request(
        &self,
        stage: &'static str,
        id: &str,
        desc: &Descriptor,
        dispatch: impl std::future::Future<Output = Result<Completion, ProviderFailure>>,
    ) -> Result<Completion, ProviderFailure> {
        self.run_bound(stage, id, Bound::semantic(desc).map_err(fail)?, dispatch)
            .await
    }

    pub(super) async fn counted_request(
        &self,
        stage: &'static str,
        id: &str,
        desc: &Descriptor,
        input: u64,
        dispatch: impl std::future::Future<Output = Result<Completion, ProviderFailure>>,
    ) -> Result<Completion, ProviderFailure> {
        let mut bound = Bound::semantic_bound(desc, true).map_err(fail)?;
        if bound.provider != "openai" || !(1..=24_576).contains(&input) {
            return Err(fail(Failure::Budget));
        }
        bound.input = input;
        self.run_bound(stage, id, bound, dispatch).await
    }

    async fn run_bound(
        &self,
        stage: &'static str,
        id: &str,
        bound: Bound,
        dispatch: impl std::future::Future<Output = Result<Completion, ProviderFailure>>,
    ) -> Result<Completion, ProviderFailure> {
        let ticket = self.reserve(stage, id, bound).map_err(fail)?;
        let result = dispatch.await;
        let (input, output, failure) = match &result {
            Ok(response) => (response.input_tokens, response.output_tokens, None),
            Err(error) => (
                error.input_tokens,
                error.output_tokens,
                Some(format!("{:?}", error.reason)),
            ),
        };
        if self.settle(ticket, input, output, failure) {
            result
        } else {
            Err(fail(Failure::UnknownAttempt))
        }
    }
}

pub(super) struct Classifier<'a, P>(pub &'a Budget, pub &'a P, pub &'static str);
impl<P: Provider> Provider for Classifier<'_, P> {
    fn descriptor(&self) -> &Descriptor {
        self.1.descriptor()
    }

    fn classify<'a>(
        &'a self,
        request: &'a classification::Request,
    ) -> crate::async_util::BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(self.0.request(
            self.2,
            &request.id,
            self.descriptor(),
            self.1.classify(request),
        ))
    }
}

pub(super) struct Verifying<'a>(pub &'a Budget, pub &'a Independent);
impl Verifier for Verifying<'_> {
    fn descriptor(&self) -> &Descriptor {
        self.1.descriptor()
    }
    fn qualified_for(&self, policy: &str) -> bool {
        self.1.qualified_for(policy)
    }

    fn assess<'a>(
        &'a self,
        request: &'a verification::Request,
    ) -> verification::VerificationFuture<'a> {
        Box::pin(self.0.request(
            "verification",
            &request.attempt,
            self.descriptor(),
            self.1.assess(request),
        ))
    }
}

pub(super) struct Embedding<'a>(pub &'a Budget, pub &'a OpenAiGraph);
impl embedding::Provider for Embedding<'_> {
    fn identity(&self) -> &EmbeddingIdentity {
        self.1.identity()
    }

    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> crate::async_util::BoxFuture<'a, Result<embedding::Batch, embedding::Failure>> {
        Box::pin(async move {
            let bound = Bound {
                provider: "openai",
                model: "text-embedding-3-small",
                input: (8192 * texts.len() as u64).min(300_000),
                output: Some(0),
                input_rate: 20_000,
                output_rate: 0,
            };
            let ticket = self
                .0
                .reserve("embedding", "index_batch", bound)
                .map_err(|_| embedding::Failure::Interrupted)?;
            let result = self.1.embed(texts).await;
            let (input, failure) = match &result {
                Ok(batch) => (batch.input_tokens, None),
                Err(error) => (None, Some(format!("{error:?}"))),
            };
            if self.0.settle(ticket, input, Some(0), failure) {
                result
            } else {
                Err(embedding::Failure::Interrupted)
            }
        })
    }
}

#[test]
fn counted_reservation_uses_the_enforced_lower_output_cap() {
    let mut verifier = config().verification;
    verifier.max_output_tokens = 2_048;
    let bound = Bound::semantic_bound(&verifier, true).unwrap();
    assert_eq!(bound.output, Some(2_048));
    assert_eq!(bound.cost(12_288, 2_048), 40_960);
    assert!(Bound::semantic(&verifier).is_err());
    for invalid in [0, 4_097] {
        verifier.max_output_tokens = invalid;
        assert!(Bound::semantic_bound(&verifier, true).is_err());
    }
}

#[test]
fn durable_incremental_admission_releases_only_known_usage_and_denies_over_limit() {
    let root = tempfile::tempdir().unwrap();
    let budget = Budget::new(root.path());
    let bound = Bound {
        provider: "fixture",
        model: "fixture",
        input: 3_000_000,
        output: Some(0),
        input_rate: 1_000_000,
        output_rate: 0,
    };
    let first = budget.reserve("fixture", "1", bound).unwrap();
    assert!(budget.reserve("fixture", "overlap", bound).is_err());
    assert!(budget.settle(first, Some(2_000_001), Some(0), None));
    assert!(budget.reserve("fixture", "denied", bound).is_err());
    assert_eq!(budget.stop_reason(), Some("budget_exhausted"));
    let records = fs::read_to_string(root.path().join("spend.jsonl")).unwrap();
    assert_eq!(records.lines().count(), 3);
    assert!(records.contains("2999999"));

    let other = tempfile::tempdir().unwrap();
    let budget = Budget::new(other.path());
    let ticket = budget.reserve("fixture", "unknown", bound).unwrap();
    assert!(!budget.settle(ticket, None, None, Some("lost response".into())));
    assert!(budget.reserve("fixture", "no retry", bound).is_err());
    assert_eq!(budget.0.lock().unwrap().held, Some(3_000_000));
    assert!(fs::read_to_string(other.path().join("spend.jsonl"))
        .unwrap()
        .contains("\"state\":\"uncertain\""));
}
