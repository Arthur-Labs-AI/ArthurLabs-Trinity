//! CGv2.5 Phase 0: concurrent dispatch, recovery and diagnostic selective routing.
use super::tests::{answer, descriptor, policy, store_seed};
use super::*;
use crate::graph_v2::benchmark::load_corpus;
use crate::graph_v2::classification::{
    route, DrexScores, MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC, SELECTIVE_NEGATIVE_AUDIT_PPM,
};
use crate::graph_v2::decision::{EscalationReason, Verdict};
use crate::graph_v2::ontology::{Direction, Label, RelationKind};
use crate::graph_v2::project::ExecutionMode;
use crate::graph_v2_classification_runtime::{execute, execute_with};
use crate::graph_v2_concurrency::{join2, ProviderLimiter};
use crate::providers::graph_embedding::OPTIONS;
use crate::recall::testing::{run, Lab};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

const TRAIN: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-train.json");
const DEV: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-development.json");

/// Every seed object in one project, then the candidates of its first object.
fn many_inputs(lab: &Lab, policy_version: &str) -> (String, Vec<Input>) {
    inputs_up_to(lab, policy_version, 12)
}

fn inputs_up_to(lab: &Lab, policy_version: &str, cap: usize) -> (String, Vec<Input>) {
    let identity = OPTIONS[0].identity("2026-11-18T00:00:00Z".into());
    let project = lab
        .store
        .create_graph_project(
            &format!("Phase 0 {}", uuid::Uuid::new_v4()),
            &identity,
            false,
        )
        .unwrap();
    let mut ids = Vec::new();
    for bytes in [TRAIN, DEV] {
        let corpus = load_corpus(bytes).unwrap();
        for checkpoint in corpus.projects.iter().map(|p| &p.checkpoints[0]) {
            for object in &checkpoint.objects {
                ids.push(store_seed(lab, &project.id, object));
            }
        }
    }
    let mut inputs = Vec::new();
    for focus in &ids {
        let discovery = lab
            .store
            .discover_graph_candidates(
                &project.id,
                focus,
                &Default::default(),
                &AtomicBool::new(false),
            )
            .unwrap();
        for input in lab
            .store
            .classification_inputs(&discovery, policy_version)
            .unwrap()
        {
            if !inputs
                .iter()
                .any(|known: &Input| known.pair.id == input.pair.id)
            {
                inputs.push(input);
            }
        }
        if inputs.len() >= cap {
            break;
        }
    }
    inputs.truncate(cap);
    assert!(
        inputs.len() >= 6,
        "fixture needs several candidates, found {}",
        inputs.len()
    );
    let coverage = inputs[0].coverage.clone();
    for input in &mut inputs {
        input.coverage = coverage.clone();
    }
    (project.id, inputs)
}

#[derive(Clone, Copy)]
enum Reply {
    Label(Label),
    /// Drex-shaped `no_relation` with the given `no_relation` probability.
    DrexNegative(f64),
    Pending,
    /// A known terminal provider failure with reported usage.
    Unavailable,
    /// The first `n` calls answer `no_relation` at once, later calls hang.
    HangAfter(usize),
}

/// A provider that records in-flight concurrency and optionally waits.
struct Tracked<'a> {
    descriptor: Descriptor,
    reply: Reply,
    delay: Duration,
    live: AtomicUsize,
    peak: AtomicUsize,
    calls: AtomicUsize,
    during: Option<&'a (dyn Fn(usize) + Send + Sync)>,
}
impl<'a> Tracked<'a> {
    fn new(descriptor: Descriptor, reply: Reply, delay_ms: u64) -> Self {
        Self {
            descriptor,
            reply,
            delay: Duration::from_millis(delay_ms),
            live: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            during: None,
        }
    }
}
impl Provider for Tracked<'_> {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn classify<'a>(
        &'a self,
        request: &'a Request,
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            let now = self.live.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak.fetch_max(now, Ordering::SeqCst);
            if let Some(during) = self.during {
                during(call);
            }
            if matches!(self.reply, Reply::Pending)
                || matches!(self.reply, Reply::HangAfter(n) if call > n)
            {
                std::future::pending::<()>().await;
            }
            if matches!(self.reply, Reply::Unavailable) {
                self.live.fetch_sub(1, Ordering::SeqCst);
                return Err(ProviderFailure {
                    reason: Failure::Unavailable,
                    input_tokens: Some(3),
                    output_tokens: Some(0),
                });
            }
            tokio::time::sleep(self.delay).await;
            self.live.fetch_sub(1, Ordering::SeqCst);
            let answers: Vec<Answer> = request
                .inputs
                .iter()
                .map(|input| match self.reply {
                    Reply::Label(label) => answer(input, label),
                    Reply::DrexNegative(p) => {
                        let mut a = answer(input, Label::NO_RELATION);
                        a.drex_scores = Some(DrexScores {
                            choice: "no_relation".into(),
                            probabilities: BTreeMap::from([("no_relation".into(), p)]),
                            margin: p,
                        });
                        a.confidence = Some(p);
                        a
                    }
                    Reply::HangAfter(_) => answer(input, Label::NO_RELATION),
                    Reply::Pending | Reply::Unavailable => unreachable!(),
                })
                .collect();
            Ok(Completion {
                bytes: serde_json::to_vec(&serde_json::json!({ "answers": answers })).unwrap(),
                reported_model: self.descriptor.revision.clone().unwrap(),
                input_tokens: Some(10),
                output_tokens: Some(10),
            })
        })
    }
}

fn single(model: &str, reasoning: bool, mode: ExecutionMode) -> Descriptor {
    let mut d = descriptor(model, reasoning, mode);
    d.max_batch = 1;
    d
}

fn begin(
    lab: &Lab,
    project: &str,
    inputs: &[Input],
    policy: &Policy,
    one: &Descriptor,
    two: &Descriptor,
) -> String {
    lab.store
        .begin_semantic_run(
            "phase0",
            project,
            inputs,
            inputs[0].coverage.clone(),
            policy,
            one,
            two,
        )
        .unwrap()
}

fn verdicts(report: &RunReport) -> Vec<String> {
    let mut v: Vec<_> = report
        .observations
        .iter()
        .map(|o| {
            format!(
                "{:?}|{:?}|{}",
                o.effective.as_ref().map(|s| s.judgement.verdict),
                o.failure,
                o.two.is_some()
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn concurrent_dispatch_matches_serial_outcomes_and_respects_the_provider_ceiling() {
    let supports = Label::Relation {
        kind: RelationKind::Supports,
        direction: Direction::AToB,
    };
    let mut results = Vec::new();
    for limiter in [
        ProviderLimiter::serial(),
        ProviderLimiter::new([("fixture", 3)], 1),
    ] {
        let lab = Lab::new();
        let (project, inputs) = many_inputs(&lab, "test-policy.1");
        let one = Tracked::new(
            single("one", false, ExecutionMode::Local),
            Reply::Label(Label::NO_RELATION),
            15,
        );
        let two = Tracked::new(
            single("two", true, ExecutionMode::Local),
            Reply::Label(supports),
            15,
        );
        let mut policy = policy(&one.descriptor);
        policy.max_requests = 256;
        policy.max_cost_microusd = 1_000_000;
        let id = begin(
            &lab,
            &project,
            &inputs,
            &policy,
            &one.descriptor,
            &two.descriptor,
        );
        let report = run(execute_with(
            &lab.store,
            &id,
            &one,
            &two,
            &AtomicBool::new(false),
            &limiter,
        ))
        .unwrap();
        // Each candidate is dispatched exactly once per stage.
        assert_eq!(one.calls.load(Ordering::SeqCst), inputs.len());
        assert_eq!(two.calls.load(Ordering::SeqCst), inputs.len());
        assert_eq!(report.requests as usize, 2 * inputs.len());
        assert!(report.accounting.iter().all(|a| a.failure.is_none()));
        let peak = one
            .peak
            .load(Ordering::SeqCst)
            .max(two.peak.load(Ordering::SeqCst));
        assert!(
            peak <= limiter.limit("fixture"),
            "peak {peak} exceeds the ceiling"
        );
        results.push((verdicts(&report), report.budget_charged_microusd, peak));
    }
    let (serial, concurrent) = (&results[0], &results[1]);
    assert_eq!(
        serial.0, concurrent.0,
        "concurrency changed semantic outcomes"
    );
    assert_eq!(
        serial.1, concurrent.1,
        "concurrency changed durable accounting"
    );
    assert_eq!(serial.2, 1);
    assert!(concurrent.2 >= 2, "no concurrency was exercised");
}

#[test]
fn cancellation_with_requests_in_flight_settles_each_once_and_never_resends() {
    let lab = Lab::new();
    let (project, inputs) = many_inputs(&lab, "test-policy.1");
    let one = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Pending,
        0,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let mut policy = policy(&one.descriptor);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000;
    let id = begin(
        &lab,
        &project,
        &inputs,
        &policy,
        &one.descriptor,
        &two.descriptor,
    );
    let stop = AtomicBool::new(false);
    let limiter = ProviderLimiter::new([("fixture", 4)], 1);
    let (report, _) = run(join2(
        execute_with(&lab.store, &id, &one, &two, &stop, &limiter),
        async {
            tokio::time::sleep(Duration::from_millis(120)).await;
            stop.store(true, Ordering::SeqCst);
        },
    ));
    report.unwrap();
    // Only the first ceiling-full of requests was ever dispatched.
    assert_eq!(one.calls.load(Ordering::SeqCst), 4);
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
    let report = lab.store.semantic_report(&id).unwrap();
    assert_eq!(report.requests, 4);
    let uncertain = report
        .accounting
        .iter()
        .filter(|a| a.failure == Some(Failure::Cancelled))
        .count();
    assert_eq!(
        uncertain, 4,
        "every dispatched request is settled as cancelled"
    );

    // A later run never resends the cancelled, possibly transmitted requests.
    let cancelled: std::collections::BTreeSet<String> = report
        .accounting
        .iter()
        .filter(|a| a.failure == Some(Failure::Cancelled))
        .flat_map(|a| a.candidates.clone())
        .collect();
    let retry = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let report = run(execute_with(
        &lab.store,
        &id,
        &retry,
        &two,
        &AtomicBool::new(false),
        &limiter,
    ))
    .unwrap();
    assert_eq!(retry.calls.load(Ordering::SeqCst), inputs.len() - 4);
    // No automatic recovery spending after an explicit cancellation.
    let s2_after_cancel = report
        .accounting
        .iter()
        .filter(|a| a.stage == Stage::Two && a.candidates.iter().any(|c| cancelled.contains(c)))
        .count();
    assert_eq!(
        s2_after_cancel, 0,
        "a cancelled S1 attempt must not buy an S2 recovery"
    );
    assert_eq!(
        stage_one_candidates(&report).len(),
        inputs.len(),
        "each candidate has exactly one S1 request"
    );
}

/// Every S1-dispatched candidate, failing if any candidate was sent twice.
fn stage_one_candidates(report: &RunReport) -> std::collections::BTreeSet<String> {
    let mut seen = std::collections::BTreeSet::new();
    for accounting in report.accounting.iter().filter(|a| a.stage == Stage::One) {
        for candidate in &accounting.candidates {
            assert!(
                seen.insert(candidate.clone()),
                "candidate {candidate} was resent"
            );
        }
    }
    seen
}

#[test]
fn crash_with_unsettled_reservations_is_not_resent_by_a_concurrent_restart() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("phase0.db");
    let one = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        5,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        5,
    );
    let (id, total, held) = {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        let (project, inputs) = many_inputs(&lab, "test-policy.1");
        let mut policy = policy(&one.descriptor);
        policy.max_requests = 256;
        policy.max_cost_microusd = 1_000_000;
        let id = begin(
            &lab,
            &project,
            &inputs,
            &policy,
            &one.descriptor,
            &two.descriptor,
        );
        // Two requests reserved by a concurrent executor, then the process dies.
        let mut held = std::collections::BTreeSet::new();
        let mut candidates = std::collections::BTreeSet::new();
        for _ in 0..2 {
            let work = lab
                .store
                .reserve_semantic_work_excluding(&id, &Stage::One, &one.descriptor, &held)
                .unwrap()
                .unwrap();
            held.insert(work.request.id);
            candidates.extend(work.request.inputs.iter().map(|i| i.pair.id.clone()));
        }
        (id, inputs.len(), candidates)
    };
    let store = CaptureStore::open(&path).unwrap();
    let limiter = ProviderLimiter::new([("fixture", 4)], 1);
    let report = run(execute_with(
        &store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
        &limiter,
    ))
    .unwrap();
    assert_eq!(one.calls.load(Ordering::SeqCst), total - 2);
    let sent = stage_one_candidates(&report);
    assert_eq!(sent.len(), total - 2);
    assert!(
        sent.is_disjoint(&held),
        "an unsettled pre-crash request was resent"
    );
}

#[test]
fn revocation_during_concurrent_flight_discards_results_and_halts_dispatch() {
    let lab = Lab::new();
    let (project, inputs) = many_inputs(&lab, "test-policy.1");
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::One, true)
        .unwrap();
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::Two, true)
        .unwrap();
    let revoke = |call: usize| {
        if call == 3 {
            lab.store
                .set_semantic_permission(&project, "fixture", &Stage::One, false)
                .unwrap();
            lab.store
                .set_semantic_permission(&project, "fixture", &Stage::Two, false)
                .unwrap();
        }
    };
    let mut one = Tracked::new(
        single("one", false, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        40,
    );
    one.during = Some(&revoke);
    let two = Tracked::new(
        single("two", true, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let mut policy = policy(&one.descriptor);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000;
    let id = begin(
        &lab,
        &project,
        &inputs,
        &policy,
        &one.descriptor,
        &two.descriptor,
    );
    let limiter = ProviderLimiter::new([("fixture", 3)], 1);
    let report = run(execute_with(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
        &limiter,
    ))
    .unwrap();
    assert_eq!(
        one.calls.load(Ordering::SeqCst),
        3,
        "no dispatch after revocation"
    );
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
    assert!(report.observations.iter().all(|o| o.effective.is_none()));
    // Requests in flight at revocation have an uncertain provider outcome and
    // stay unknown; never-dispatched candidates carry the permission failure.
    // Neither group may fall through to S2.
    let failures: Vec<_> = report.observations.iter().map(|o| o.failure).collect();
    assert_eq!(
        failures
            .iter()
            .filter(|f| **f == Some(Failure::UnknownAttempt))
            .count(),
        3,
        "{failures:?}"
    );
    assert_eq!(
        failures
            .iter()
            .filter(|f| **f == Some(Failure::Permission))
            .count(),
        inputs.len() - 3,
        "{failures:?}"
    );
}

fn drex_semantic(input: &Input, label: Label, no_relation: Option<f64>) -> Semantic {
    let mut a = answer(input, label);
    a.drex_scores = no_relation.map(|p| DrexScores {
        choice: "no_relation".into(),
        probabilities: BTreeMap::from([("no_relation".into(), p)]),
        margin: p,
    });
    a.semantic(input, &crate::providers::graph_drex::descriptor())
        .unwrap()
}

fn selective_policy(routine_ppm: u32) -> Policy {
    let mut p = policy(&crate::providers::graph_drex::descriptor());
    p.version = MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC.into();
    p.calibration = None;
    p.high_risk = Default::default();
    p.audit_ppm = SELECTIVE_NEGATIVE_AUDIT_PPM
        .iter()
        .map(|(s, r)| ((*s).into(), *r))
        .collect();
    p.audit_ppm.insert("routine".into(), routine_ppm);
    p.audit_ppm.insert("near_threshold".into(), routine_ppm);
    p.audit_ppm.insert("single_channel".into(), routine_ppm);
    p.audit_ppm.insert("mixed_language".into(), routine_ppm);
    p
}

/// A valid fixture input for building semantics, plus a routed copy whose
/// claim text carries no cue word. Routing reads only the routed copy; claim
/// text is rewritten there because the original must stay source-valid.
fn plain_input(lab: &Lab) -> (Input, Input) {
    let (_, inputs) = many_inputs(lab, MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC);
    let input = inputs.into_iter().next().unwrap();
    let mut routed = input.clone();
    routed.a.claim.statement = "The kiosk keeps transaction records on-device".into();
    routed.b.claim.statement = "Weekly reports are shared with the team".into();
    (input, routed)
}

#[test]
fn selective_negative_route_closes_only_confident_uncued_negatives() {
    let lab = Lab::new();
    let (valid, input) = plain_input(&lab);
    let drex = crate::providers::graph_drex::descriptor();
    let policy = selective_policy(1);
    let close = route(
        "run",
        &input,
        &drex_semantic(&valid, Label::NO_RELATION, Some(0.97)),
        &drex,
        &policy,
    );
    assert!(close.reasons.is_empty(), "{:?}", close.reasons);
    assert!(close.sample.as_ref().is_some_and(|s| !s.sampled));

    let low = route(
        "run",
        &input,
        &drex_semantic(&valid, Label::NO_RELATION, Some(0.85)),
        &drex,
        &policy,
    );
    assert_eq!(low.reasons, vec![EscalationReason::LowConfidence]);

    let unscored = route(
        "run",
        &input,
        &drex_semantic(&valid, Label::NO_RELATION, None),
        &drex,
        &policy,
    );
    assert_eq!(unscored.reasons, vec![EscalationReason::LowConfidence]);

    let positive = Label::Relation {
        kind: RelationKind::Duplicates,
        direction: Direction::Symmetric,
    };
    let positive = route(
        "run",
        &input,
        &drex_semantic(&valid, positive, Some(0.01)),
        &drex,
        &policy,
    );
    assert!(
        positive
            .reasons
            .contains(&EscalationReason::MissingEvidence),
        "a positive never bypasses S2"
    );

    for cue in [
        "Use the east gate instead of the south gate",
        "Входът вече не е южният",
    ] {
        let mut cued = input.clone();
        cued.b.claim.statement = cue.into();
        let routed = route(
            "run",
            &cued,
            &drex_semantic(&valid, Label::NO_RELATION, Some(0.99)),
            &drex,
            &policy,
        );
        assert!(
            routed.reasons.contains(&EscalationReason::HighConsequence),
            "{cue}"
        );
    }

    let mut mixed = input.clone();
    mixed.b.claim.statement = "Седмичните отчети се споделят с екипа".into();
    let routed = route(
        "run",
        &mixed,
        &drex_semantic(&valid, Label::NO_RELATION, Some(0.99)),
        &drex,
        &policy,
    );
    assert_eq!(routed.stratum, "mixed_language");

    let audited = route(
        "run",
        &input,
        &drex_semantic(&valid, Label::NO_RELATION, Some(0.92)),
        &drex,
        &selective_policy(1_000_000),
    );
    assert_eq!(audited.reasons, vec![EscalationReason::NegativeAudit]);
    assert_eq!(audited.stratum, "near_threshold");
}

#[test]
fn production_confidence_first_without_a_receipt_still_escalates_every_candidate() {
    let lab = Lab::new();
    let (valid, input) = plain_input(&lab);
    let drex = crate::providers::graph_drex::descriptor();
    for version in [
        crate::graph_v2::classification::CONFIDENCE_FIRST_ROUTING,
        crate::graph_v2::classification::MUSE_DIAGNOSTIC_ROUTING,
    ] {
        let mut p = selective_policy(1);
        p.version = version.into();
        let routed = route(
            "run",
            &input,
            &drex_semantic(&valid, Label::NO_RELATION, Some(0.999)),
            &drex,
            &p,
        );
        assert_eq!(
            routed.reasons,
            vec![EscalationReason::UncalibratedConfidence],
            "{version}"
        );
    }
}

#[test]
fn selective_run_sends_only_escalated_candidates_to_s2() {
    let lab = Lab::new();
    let (project, inputs) = many_inputs(&lab, MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC);
    lab.store
        .set_semantic_permission(&project, "drex", &Stage::One, true)
        .unwrap();
    let one = Tracked::new(
        crate::providers::graph_drex::descriptor(),
        Reply::DrexNegative(0.97),
        5,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        5,
    );
    let mut policy = selective_policy(1);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000_000;
    let id = begin(
        &lab,
        &project,
        &inputs,
        &policy,
        &one.descriptor,
        &two.descriptor,
    );
    let report = run(execute_with(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
        &ProviderLimiter::phase0(),
    ))
    .unwrap();
    let escalated = report
        .observations
        .iter()
        .filter(|o| o.route.as_ref().is_some_and(|r| !r.reasons.is_empty()))
        .count();
    assert_eq!(two.calls.load(Ordering::SeqCst), escalated);
    assert!(
        escalated < inputs.len(),
        "the fixture should close at least one confident negative"
    );
    for o in &report.observations {
        assert_eq!(o.failure, None);
        let negative = o.effective.as_ref().unwrap().judgement.verdict
            == Verdict::Classified(Label::NO_RELATION);
        assert!(negative);
        if o.route.as_ref().unwrap().reasons.is_empty() {
            assert!(o.two.is_none(), "closed negatives skip S2");
            assert!(
                o.route.as_ref().unwrap().sample.is_some(),
                "closed negatives carry audit provenance"
            );
        }
    }
}

#[test]
fn serial_wrapper_is_unchanged_for_existing_callers() {
    let lab = Lab::new();
    let (project, inputs) = many_inputs(&lab, "test-policy.1");
    let one = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        2,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        2,
    );
    let mut policy = policy(&one.descriptor);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000;
    let id = begin(
        &lab,
        &project,
        &inputs,
        &policy,
        &one.descriptor,
        &two.descriptor,
    );
    run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(one.peak.load(Ordering::SeqCst), 1);
    assert_eq!(two.peak.load(Ordering::SeqCst), 1);
}

fn granted_run(lab: &Lab, one: &Tracked<'_>, two: &Tracked<'_>) -> (String, String, Vec<Input>) {
    let (project, inputs) = many_inputs(lab, "test-policy.1");
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::One, true)
        .unwrap();
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::Two, true)
        .unwrap();
    let mut policy = policy(&one.descriptor);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000;
    let id = begin(
        lab,
        &project,
        &inputs,
        &policy,
        &one.descriptor,
        &two.descriptor,
    );
    (project, id, inputs)
}

#[test]
fn revoking_only_s1_never_falls_through_to_another_provider() {
    let lab = Lab::new();
    let one = Tracked::new(
        single("one", false, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let (project, id, inputs) = granted_run(&lab, &one, &two);
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::One, false)
        .unwrap();
    let limiter = ProviderLimiter::new([("fixture", 3)], 1);
    let report = run(execute_with(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
        &limiter,
    ))
    .unwrap();
    assert_eq!(one.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        two.calls.load(Ordering::SeqCst),
        0,
        "S1 revocation must not trigger S2 spending"
    );
    assert!(report
        .observations
        .iter()
        .all(|o| o.failure == Some(Failure::Permission) && o.effective.is_none()));
    assert_eq!(report.observations.len(), inputs.len());
}

#[test]
fn unknown_s1_attempts_are_never_resent_and_recovery_is_a_separately_recorded_s2_request() {
    // Unknown: a reserved, never-settled S1 request from a crashed process.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("fallthrough.db");
    let one = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let (id, held) = {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        let (_, id, _) = granted_run(&lab, &one, &two);
        let work = lab
            .store
            .reserve_semantic_work(&id, &Stage::One, &one.descriptor)
            .unwrap()
            .unwrap();
        (id, work.request.inputs[0].pair.id.clone())
    };
    let store = CaptureStore::open(&path).unwrap();
    let report = run(execute_with(
        &store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
        &ProviderLimiter::phase0(),
    ))
    .unwrap();
    let held_obs = report
        .observations
        .iter()
        .find(|o| o.input.pair.id == held)
        .unwrap();
    // S1 is never resent for the unknown attempt...
    assert!(
        !stage_one_candidates(&report).contains(&held),
        "the unknown S1 request was resent"
    );
    // ...and the recovery is one separately reserved S2 request with a durable route.
    let s2_for_held = report
        .accounting
        .iter()
        .filter(|a| a.stage == Stage::Two && a.candidates.contains(&held))
        .count();
    assert_eq!(s2_for_held, 1);
    assert_eq!(held_obs.route.as_ref().unwrap().stratum, "provider_failure");
    assert!(held_obs.one.is_none() && held_obs.two.is_some());

    // Known terminal failure: S2 recovery is separately reserved and recorded.
    let lab = Lab::new();
    let failing = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Unavailable,
        0,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let (_, id, inputs) = granted_run(&lab, &failing, &two);
    let report = run(execute_with(
        &lab.store,
        &id,
        &failing,
        &two,
        &AtomicBool::new(false),
        &ProviderLimiter::phase0(),
    ))
    .unwrap();
    assert_eq!(two.calls.load(Ordering::SeqCst), inputs.len());
    for o in &report.observations {
        assert!(o.two.is_some());
        assert_eq!(
            o.route.as_ref().unwrap().stratum,
            "provider_failure",
            "the recovery decision is durable"
        );
    }
    assert!(report
        .accounting
        .iter()
        .filter(|a| a.stage == Stage::One)
        .all(|a| a.failure == Some(Failure::Unavailable)));
}

#[test]
fn cancellation_settles_completed_responses_and_leaves_only_outstanding_ones_uncertain() {
    let lab = Lab::new();
    let one = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::HangAfter(2),
        0,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let (_, id, _) = granted_run(&lab, &one, &two);
    let stop = AtomicBool::new(false);
    let limiter = ProviderLimiter::new([("fixture", 4)], 1);
    let (report, _) = run(join2(
        execute_with(&lab.store, &id, &one, &two, &stop, &limiter),
        async {
            tokio::time::sleep(Duration::from_millis(150)).await;
            stop.store(true, Ordering::SeqCst);
        },
    ));
    report.unwrap();
    let report = lab.store.semantic_report(&id).unwrap();
    let settled = report
        .accounting
        .iter()
        .filter(|a| a.failure.is_none() && !a.estimated)
        .count();
    let uncertain = report
        .accounting
        .iter()
        .filter(|a| a.failure == Some(Failure::Cancelled))
        .count();
    assert_eq!(
        settled, 2,
        "completed responses are settled with their real usage"
    );
    assert_eq!(
        uncertain, 4,
        "only requests still outstanding at stop are uncertain"
    );
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
}

/// Offline instrumentation for native per-request overhead (reserve + settle),
/// the component the clean-room audit shows as ~0.4 s between S2 requests.
/// Run with: cargo test --lib native_request_overhead -- --ignored --nocapture
#[test]
#[ignore = "diagnostic timing"]
fn native_request_overhead() {
    let lab = Lab::new();
    let (project, inputs) = inputs_up_to(&lab, "test-policy.1", 128);
    let one = Tracked::new(
        single("one", false, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Local),
        Reply::Label(Label::NO_RELATION),
        0,
    );
    let mut policy = policy(&one.descriptor);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000;
    let id = begin(
        &lab,
        &project,
        &inputs,
        &policy,
        &one.descriptor,
        &two.descriptor,
    );
    let bytes: usize = inputs
        .iter()
        .map(|i| serde_json::to_vec(i).unwrap().len())
        .sum();
    let started = std::time::Instant::now();
    run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    let elapsed = started.elapsed();
    let requests = one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst);
    println!(
        "CG25_NATIVE_OVERHEAD {}",
        serde_json::json!({
            "observations": inputs.len(), "mean_input_bytes": bytes / inputs.len(),
            "requests": requests, "total_ms": elapsed.as_millis(),
            "ms_per_request": elapsed.as_secs_f64() * 1000.0 / requests as f64
        })
    );
}

#[test]
fn revocation_in_one_source_job_halts_only_that_job_under_a_shared_ceiling() {
    let lab = Lab::new();
    let (project_a, inputs_a) = many_inputs(&lab, "test-policy.1");
    let (project_b, inputs_b) = many_inputs(&lab, "test-policy.1");
    for project in [&project_a, &project_b] {
        lab.store
            .set_semantic_permission(project, "fixture", &Stage::One, true)
            .unwrap();
        lab.store
            .set_semantic_permission(project, "fixture", &Stage::Two, true)
            .unwrap();
    }
    let revoke = |call: usize| {
        if call == 2 {
            lab.store
                .set_semantic_permission(&project_a, "fixture", &Stage::One, false)
                .unwrap();
            lab.store
                .set_semantic_permission(&project_a, "fixture", &Stage::Two, false)
                .unwrap();
        }
    };
    // One provider object per job, one shared limiter (no per-job semaphore).
    let mut one_a = Tracked::new(
        single("one", false, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        30,
    );
    one_a.during = Some(&revoke);
    let one_b = Tracked::new(
        single("one", false, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        30,
    );
    let two = Tracked::new(
        single("two", true, ExecutionMode::Cloud),
        Reply::Label(Label::NO_RELATION),
        5,
    );
    let mut policy = policy(&one_a.descriptor);
    policy.max_requests = 256;
    policy.max_cost_microusd = 1_000_000;
    let run_a = begin(
        &lab,
        &project_a,
        &inputs_a,
        &policy,
        &one_a.descriptor,
        &two.descriptor,
    );
    let run_b = begin(
        &lab,
        &project_b,
        &inputs_b,
        &policy,
        &one_b.descriptor,
        &two.descriptor,
    );
    let limiter = ProviderLimiter::new([("fixture", 3)], 1);
    let stop = AtomicBool::new(false);
    let (a, b) = run(join2(
        execute_with(&lab.store, &run_a, &one_a, &two, &stop, &limiter),
        execute_with(&lab.store, &run_b, &one_b, &two, &stop, &limiter),
    ));
    let (a, b) = (a.unwrap(), b.unwrap());
    assert!(
        a.observations.iter().all(|o| o.effective.is_none()),
        "revoked job published nothing"
    );
    assert!(
        stage_one_candidates(&a).len() < inputs_a.len(),
        "revoked job stopped dispatching"
    );
    assert!(
        b.observations
            .iter()
            .all(|o| o.failure.is_none() && o.effective.is_some()),
        "other job unaffected"
    );
    let s2_for_a = a
        .accounting
        .iter()
        .filter(|x| x.stage == Stage::Two)
        .count();
    assert_eq!(
        s2_for_a, 0,
        "revocation never falls through to S2 in the revoked job"
    );
    let peak = one_a.peak.load(Ordering::SeqCst) + one_b.peak.load(Ordering::SeqCst);
    assert!(peak <= 3 + 3, "sanity");
    assert!(
        one_a
            .peak
            .load(Ordering::SeqCst)
            .max(one_b.peak.load(Ordering::SeqCst))
            <= 3
    );
}

/// Records every dispatch (stage, candidates, start and end) for ordering checks.
struct Logged<'a> {
    inner: Tracked<'a>,
    stage: Stage,
    log: &'a std::sync::Mutex<Vec<(Stage, Vec<String>, std::time::Instant, std::time::Instant)>>,
    /// Extra delay for calls whose 1-based index is listed (slow Drex batches).
    slow: &'a [usize],
}
impl Provider for Logged<'_> {
    fn descriptor(&self) -> &Descriptor {
        self.inner.descriptor()
    }
    fn classify<'a>(
        &'a self,
        request: &'a Request,
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            let started = std::time::Instant::now();
            let call = self.inner.calls.load(Ordering::SeqCst) + 1;
            if self.slow.contains(&call) {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            let result = self.inner.classify(request).await;
            let candidates = request.inputs.iter().map(|i| i.pair.id.clone()).collect();
            self.log.lock().unwrap().push((
                self.stage.clone(),
                candidates,
                started,
                std::time::Instant::now(),
            ));
            result
        })
    }
}

#[test]
fn streaming_starts_s2_before_s1_finishes_and_never_runs_s2_ahead_of_its_own_s1() {
    use crate::graph_v2_classification_runtime::execute_streaming;
    let supports = Label::Relation {
        kind: RelationKind::Supports,
        direction: Direction::AToB,
    };
    let mut outcomes = Vec::new();
    for streaming in [false, true] {
        let lab = Lab::new();
        let (project, inputs) = many_inputs(&lab, "test-policy.1");
        let log = std::sync::Mutex::new(Vec::new());
        let slow = [inputs.len()]; // the last Drex batch is slow
        let one = Logged {
            inner: Tracked::new(
                single("one", false, ExecutionMode::Local),
                Reply::Label(Label::NO_RELATION),
                5,
            ),
            stage: Stage::One,
            log: &log,
            slow: &slow,
        };
        let two = Logged {
            inner: Tracked::new(
                single("two", true, ExecutionMode::Local),
                Reply::Label(supports),
                5,
            ),
            stage: Stage::Two,
            log: &log,
            slow: &[],
        };
        let mut policy = policy(one.descriptor());
        policy.max_requests = 256;
        policy.max_cost_microusd = 1_000_000;
        let id = begin(
            &lab,
            &project,
            &inputs,
            &policy,
            one.descriptor(),
            two.descriptor(),
        );
        let limiter = ProviderLimiter::new([("fixture", 3)], 1);
        let report = if streaming {
            run(execute_streaming(
                &lab.store,
                &id,
                &one,
                &two,
                &AtomicBool::new(false),
                &limiter,
            ))
            .unwrap()
        } else {
            run(execute_with(
                &lab.store,
                &id,
                &one,
                &two,
                &AtomicBool::new(false),
                &limiter,
            ))
            .unwrap()
        };
        let log = log.lock().unwrap().clone();
        let last_s1_end = log
            .iter()
            .filter(|e| e.0 == Stage::One)
            .map(|e| e.3)
            .max()
            .unwrap();
        let first_s2_start = log
            .iter()
            .filter(|e| e.0 == Stage::Two)
            .map(|e| e.2)
            .min()
            .unwrap();
        if streaming {
            assert!(first_s2_start < last_s1_end, "S2 waited for every S1 batch");
        } else {
            assert!(
                first_s2_start >= last_s1_end,
                "sequential mode must keep stage order"
            );
        }
        // Per candidate, S2 starts only after that candidate's S1 finished.
        for (stage, candidates, start, _) in log.iter().filter(|e| e.0 == Stage::Two) {
            assert_eq!(*stage, Stage::Two);
            for c in candidates {
                let s1_end = log
                    .iter()
                    .find(|e| e.0 == Stage::One && e.1.contains(c))
                    .map(|e| e.3)
                    .expect("S2 dispatched for a candidate with no S1 request");
                assert!(*start >= s1_end, "S2 ran ahead of its own S1 answer");
            }
        }
        assert_eq!(one.inner.calls.load(Ordering::SeqCst), inputs.len());
        assert_eq!(two.inner.calls.load(Ordering::SeqCst), inputs.len());
        outcomes.push((
            verdicts(&report),
            report.budget_charged_microusd,
            report.requests,
        ));
    }
    assert_eq!(
        outcomes[0], outcomes[1],
        "streaming changed outcomes or accounting"
    );
}
