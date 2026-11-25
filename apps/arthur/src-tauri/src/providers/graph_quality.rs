//! Isolated, pre-approved quality evaluation. Never registered with the app.
use super::*;
use crate::graph_v2::{
    classification::{self, audit_metrics, Calibration, Input, Observation},
    decision::EscalationReason,
    ONTOLOGY_VERSION,
};
use crate::graph_v2_classification_runtime::execute_stages;
use crate::storage::graph_v2_classification::RunReport;
use serde::Serialize;

#[path = "graph_drex_phase2a.rs"]
mod phase2a;
#[path = "graph_reliability.rs"]
mod reliability;
#[path = "graph_quality_budget.rs"]
mod spending;
use spending::Budget;

const CASES: &str =
    include_str!("../../../../../docs/architecture/cognitive-graph-v2/quality/development.tsv");
const AUDIT: &str =
    include_str!("../../../../../docs/architecture/cognitive-graph-v2/quality/smoke-audit.json");
const LIMIT: usize = 3;
const BENCHMARK_POLICY: &str = "cg2.quality.1";
const PILOT: [&str; 12] = [
    "02", "06", "10", "13", "18", "21", "27", "33", "39", "43", "46", "50",
];

#[derive(Clone, Debug)]
struct Case<'a> {
    id: &'a str,
    language: &'a str,
    a: Vec<&'a str>,
    b: Vec<&'a str>,
    gold: Label,
}
fn cases() -> Vec<Case<'static>> {
    let mut ids = BTreeSet::new();
    CASES
        .lines()
        .skip(1)
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            let [id, language, kind, direction, _challenge, a, b, rationale] = fields.as_slice()
            else {
                panic!("invalid development row");
            };
            assert!(
                ids.insert(*id)
                    && !rationale.trim().is_empty()
                    && matches!(*language, "en" | "bg" | "mixed")
            );
            let label = if *kind == "no_relation" {
                assert_eq!(*direction, "-");
                Label::NO_RELATION
            } else {
                let kind: RelationKind = serde_json::from_value(json!(kind)).unwrap();
                let direction: Direction = serde_json::from_value(json!(direction)).unwrap();
                kind.endpoints(direction, "a", "b").unwrap();
                Label::Relation { kind, direction }
            };
            let a: Vec<_> = a.split(" ¶ ").collect();
            let b: Vec<_> = b.split(" ¶ ").collect();
            assert!(a.iter().chain(&b).all(|s| !s.trim().is_empty()) && a.len() * b.len() <= LIMIT);
            Case {
                id,
                language,
                a,
                b,
                gold: label,
            }
        })
        .collect()
}
impl Case<'_> {
    fn gold(&self, a: usize, b: usize) -> Label {
        if a == 0 && b == 0 {
            self.gold
        } else {
            Label::NO_RELATION
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum Arm {
    A,
    B,
    C,
    D,
}
const ARMS: [Arm; 4] = [Arm::A, Arm::B, Arm::C, Arm::D];

fn policy(arm: Arm, calibration: Option<&Calibration>, pilot: bool) -> Policy {
    Policy {
        version: BENCHMARK_POLICY.into(),
        seed: 2041,
        audit_ppm: if pilot {
            BTreeMap::from([("routine".into(), 1_000_000)])
        } else {
            BTreeMap::from([
                ("routine".into(), 250_000),
                ("risk".into(), 750_000),
                ("conditional".into(), 500_000),
                ("bg_mixed".into(), 500_000),
                ("channel_disagreement".into(), 500_000),
            ])
        },
        high_risk: BTreeSet::from([
            RelationKind::DependsOn,
            RelationKind::Contradicts,
            RelationKind::Supersedes,
        ]),
        calibration: calibration.cloned(),
        previous_error_claims: BTreeSet::new(),
        max_requests: 5,
        max_tokens: 350_000,
        max_cost_microusd: arm_budget(&config(), arm),
        max_retries: 0,
    }
}
fn arm_budget(cfg: &Config, arm: Arm) -> u64 {
    // Nace's documented maximum packed input, with whole micro-USD rounding.
    let s1 = 7_865;
    let s2 = cfg.s2.reserve(cfg.s2.max_input_bytes).unwrap();
    let verify = cfg
        .verification
        .reserve(cfg.verification.max_input_bytes)
        .unwrap()
        * LIMIT as u64;
    verify
        + match arm {
            Arm::A => s1,
            Arm::B => s2,
            Arm::C | Arm::D => s1 + s2,
        }
}
const INDEX_BUDGET: u64 = 5_000;
async fn classify_arm(
    lab: &Lab,
    run_id: &str,
    arm: Arm,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
) -> crate::storage::graph_v2_classification::Result<RunReport> {
    match arm {
        Arm::A => {
            execute_stages(&lab.store, run_id, one, two, stop, &[Stage::One]).await?;
            lab.store.benchmark_adapt_s1(run_id, true)?;
            lab.store.semantic_report(run_id)
        }
        Arm::B => execute_stages(&lab.store, run_id, one, two, stop, &[Stage::Two]).await,
        Arm::C | Arm::D => {
            let first = execute_stages(&lab.store, run_id, one, two, stop, &[Stage::One]).await?;
            if first
                .accounting
                .iter()
                .any(|a| a.estimated || a.failure == Some(Failure::CostOverrun))
            {
                return Err(Failure::UnknownAttempt.into());
            }
            if arm == Arm::C {
                lab.store.benchmark_adapt_s1(run_id, false)?;
            }
            execute_stages(&lab.store, run_id, one, two, stop, &[Stage::Two]).await
        }
    }
}

fn verifier_operation_key(cfg: &Config) -> String {
    fingerprint(&(
        verification::POLICY,
        verification::SYSTEM_INSTRUCTIONS,
        verifier_schema(),
        &cfg.verification,
        include_str!("graph_semantic.rs"),
        include_str!("graph_verifier_wire.rs"),
        include_str!("graph_scr.rs"),
        include_str!("../graph_v2/semantic_representation.rs"),
        include_str!("../graph_v2/verification.rs"),
        include_str!("../graph_v2/semantic_contract.rs"),
        include_str!("graph_smoke.rs"),
    ))
}
fn verifier_receipt_matches(cfg: &Config) -> bool {
    // Bind the narrow operation result to the exact audited descriptor, prompt,
    // schema, transport and P4 policy. No receipt is minted by this benchmark.
    let audit: Value = serde_json::from_str(AUDIT).unwrap();
    let wire = verifier_operation_key(cfg);
    audit["schema"] == "cg2.smoke.audit.1"
        && audit["source_and_permission_checks"] == "PASS"
        && audit["verified"] == 1
        && audit["verifier"]["policy"] == verification::POLICY
        && audit["verifier"]
            .as_object()
            .is_some_and(|audit_descriptor| {
                let configured = serde_json::to_value(&cfg.verification).unwrap();
                audit_descriptor
                    .iter()
                    .filter(|(key, _)| key.as_str() != "policy")
                    .all(|(key, value)| configured.get(key) == Some(value))
            })
        && wire
            == include_str!(
            "../../../../../docs/architecture/cognitive-graph-v2/quality/verifier-operation.sha256"
        )
            .trim()
}

fn slot(claim: &Claim, lines: &[&str]) -> Option<usize> {
    let mut offset = 0;
    let mut matched = None;
    for (index, line) in lines.iter().enumerate() {
        let end = offset + line.len();
        if !claim.anchors.is_empty()
            && claim
                .anchors
                .iter()
                .all(|s| s.field == Field::Body && s.start_utf8 >= offset && s.end_utf8 <= end)
        {
            if matched.replace(index).is_some() {
                return None;
            }
        }
        offset = end + 1;
    }
    matched
}
fn label(semantic: Option<&classification::Semantic>) -> Option<Label> {
    match semantic?.judgement.verdict {
        Verdict::Classified(label) => Some(label),
        _ => None,
    }
}

#[derive(Clone, Serialize)]
struct Row {
    case: String,
    language: String,
    a: usize,
    b: usize,
    gold: Label,
    rank: Option<usize>,
    scheduled: bool,
    s1: Option<Label>,
    s2: Option<Label>,
    predicted: Option<Label>,
    persisted: Option<Label>,
    verifier_status: Option<Status>,
    verifier_reason: Option<Reason>,
    classification_failure: Option<Failure>,
    audit: Option<crate::graph_v2::decision::AuditSample>,
    audit_only: bool,
    exact_recovery: bool,
}
fn prototype(case: &Case<'_>, a: usize, b: usize) -> Row {
    Row {
        case: case.id.into(),
        language: case.language.into(),
        a,
        b,
        gold: case.gold(a, b),
        rank: None,
        scheduled: false,
        s1: None,
        s2: None,
        predicted: None,
        persisted: None,
        verifier_status: None,
        verifier_reason: None,
        classification_failure: None,
        audit: None,
        audit_only: false,
        exact_recovery: false,
    }
}

#[derive(Default, Serialize)]
struct Counts {
    tp: usize,
    fp: usize,
    fn_: usize,
}
fn ratio(n: usize, d: usize) -> Option<f64> {
    (d > 0).then(|| n as f64 / d as f64)
}
fn kind(label: Option<Label>) -> String {
    match label {
        Some(Label::Relation { kind, .. }) => {
            serde_json::to_value(kind).unwrap().as_str().unwrap().into()
        }
        Some(Label::NoRelation {}) => "no_relation".into(),
        None => "unresolved".into(),
    }
}
fn metrics(rows: &[Row], extra_verified: usize) -> Value {
    let mut kinds: BTreeMap<String, Counts> = RelationKind::ALL
        .iter()
        .map(|&k| {
            (
                kind(Some(Label::Relation {
                    kind: k,
                    direction: Direction::AToB,
                })),
                Counts::default(),
            )
        })
        .collect();
    let mut confusion = BTreeMap::<String, BTreeMap<String, usize>>::new();
    let (mut hits, mut positives, mut correct, mut direction_ok, mut direction_eligible) =
        (0, 0, 0, 0, 0);
    let (mut verifier_false_accept, mut verifier_false_reject, mut unresolved_verification) =
        (0, 0, 0);
    let (mut fp, mut fn_, mut tp) = (extra_verified, 0, 0);
    for row in rows {
        let expected = kind(Some(row.gold));
        let actual = kind(row.predicted);
        *confusion
            .entry(expected.clone())
            .or_default()
            .entry(actual.clone())
            .or_default() += 1;
        if let Some(counts) = kinds.get_mut(&expected) {
            positives += 1;
            hits += usize::from(row.rank.is_some());
            if actual == expected {
                counts.tp += 1;
            } else {
                counts.fn_ += 1;
            }
            if let Label::Relation { direction, .. } = row.gold {
                if direction != Direction::Symmetric && actual == expected {
                    direction_eligible += 1;
                    direction_ok += usize::from(row.predicted == Some(row.gold));
                }
            }
        }
        if actual != expected {
            if let Some(counts) = kinds.get_mut(&actual) {
                counts.fp += 1;
            }
        }
        correct += usize::from(row.predicted == Some(row.gold));
        let gold_positive = row.gold != Label::NO_RELATION;
        let exact = gold_positive && row.persisted == Some(row.gold);
        tp += usize::from(exact);
        fn_ += usize::from(gold_positive && !exact);
        fp += usize::from(row.persisted.is_some() && !exact);
        verifier_false_accept +=
            usize::from(row.verifier_status == Some(Status::Verified) && !exact);
        verifier_false_reject += usize::from(
            row.verifier_status == Some(Status::Rejected)
                && row.verifier_reason != Some(Reason::NoRelation)
                && gold_positive
                && row.predicted == Some(row.gold),
        );
        unresolved_verification += usize::from(matches!(
            row.verifier_status,
            Some(Status::Deferred | Status::Suggested | Status::Stale | Status::ReviewRequired)
        ));
    }
    let per_kind: BTreeMap<_, _> = kinds
        .into_iter()
        .map(|(label, c)| {
            let score = json!({"precision":ratio(c.tp,c.tp+c.fp),"recall":ratio(c.tp,c.tp+c.fn_),
            "f1":ratio(2*c.tp,2*c.tp+c.fp+c.fn_),"counts":c});
            (label, score)
        })
        .collect();
    json!({"pairs":rows.len(),"strict_accuracy":ratio(correct,rows.len()),
        "candidate_recall":ratio(hits,positives),
        "candidate_recall_at_3":ratio(rows.iter().filter(|r|r.gold!=Label::NO_RELATION && r.rank.is_some_and(|k|k<=3)).count(),positives),
        "scheduled_recall":ratio(rows.iter().filter(|r|r.gold!=Label::NO_RELATION && r.scheduled).count(),positives),"direction_accuracy":ratio(direction_ok,direction_eligible),
        "direction_denominator":direction_eligible,"confusion":confusion,"per_kind":per_kind,
        "verified_exact":{"tp":tp,"fp":fp,"fn":fn_,"precision":ratio(tp,tp+fp),
            "recall":ratio(tp,tp+fn_),"f1":ratio(2*tp,2*tp+fp+fn_)},
        "verifier_false_accepts":verifier_false_accept+extra_verified,"verifier_false_rejects":verifier_false_reject,
        "unresolved_verification":unresolved_verification,"audit_sampled":rows.iter().filter(|r|r.audit.as_ref().is_some_and(|a|a.sampled)).count(),
        "audit_only":rows.iter().filter(|r|r.audit_only).count(),
        "exact_verified_audit_recoveries":rows.iter().filter(|r|r.exact_recovery).count()})
}

fn extraction_grade(value: &Extraction, lines: &[&str]) -> Value {
    let mut slots = BTreeMap::<usize, Vec<&Claim>>::new();
    for claim in &value.claims {
        if let Some(index) = slot(claim, lines) {
            slots.entry(index).or_default().push(claim);
        }
    }
    let mut matched = 0;
    let mut fully_anchored = 0;
    for (index, line) in lines.iter().enumerate() {
        if let Some([claim]) = slots.get(&index).map(Vec::as_slice) {
            matched += 1;
            fully_anchored += usize::from(
                claim
                    .anchors
                    .iter()
                    .any(|span| span.quote.trim() == line.trim()),
            );
        }
    }
    json!({"status":value.status,"expected_claims":lines.len(),"output_claims":value.claims.len(),
        "unique_slots":matched,"unmatched_or_split_slots":lines.len()-matched,"exact_sentence_anchors":fully_anchored})
}

struct BenchProviders<'a> {
    ai: &'a AiService,
    extractor: &'a OpenAiSemantic,
    one: &'a dyn Provider,
    two: &'a dyn Provider,
    verifier: &'a dyn Verifier,
}
struct Prepared {
    file: PathBuf,
    project: String,
    candidates: Vec<Input>,
    pairs: BTreeMap<String, (usize, usize)>,
    ranks: BTreeMap<(usize, usize), usize>,
}

async fn prepare(
    root: &Path,
    case: &Case<'_>,
    budget: &Budget,
    cfg: &Config,
    p: &BenchProviders<'_>,
    journal: &mut Journal,
) -> Result<Prepared, Failure> {
    let file = root.join(format!("{}-shared.sqlite", case.id));
    let lab = Lab {
        store: CaptureStore::open(&file).unwrap(),
    };
    let identity = OPTIONS[2].identity("2026-11-19T00:00:00Z".into());
    let project = lab
        .store
        .create_graph_project("Synthetic quality development", &identity, true)
        .unwrap()
        .id;
    lab.store
        .set_semantic_permission(&project, "drex", &Stage::One, true)
        .unwrap();
    lab.store
        .set_semantic_permission(&project, "openai", &Stage::Two, true)
        .unwrap();
    lab.store
        .set_verifier_permission(&project, "openai", true)
        .unwrap();
    let mut objects = Vec::new();
    for (side, lines) in [&case.a, &case.b].into_iter().enumerate() {
        let title = if side == 0 { "Source A" } else { "Source B" };
        let body = lines.join("\n");
        let object = lab.object(&project, "idea", title, &body);
        let source = lab.store.graph_claim_source(&project, &object).unwrap();
        assert_eq!(&source.snapshot().key.project.0, &project);
        assert_eq!(source.snapshot().body, body);
        let attempt = format!("quality/{}/extraction/{side}", case.id);
        let payload = json!({"title":title,"body":body}).to_string();
        let wire = structured_body(
            &cfg.extraction,
            EXTRACT_INSTRUCTIONS,
            &payload,
            "cg2_extraction",
            extraction_schema(),
        );
        assert!(check_body(&cfg.extraction, &wire).is_ok());
        let response = budget
            .request(
                "extraction",
                &attempt,
                &cfg.extraction,
                p.extractor.send(&wire, &attempt),
            )
            .await
            .map_err(|error| error.reason)?;
        let parsed = extraction(&response.bytes, source.snapshot());
        journal.append(
            json!({"case":case.id,"side":side,"stage":"extraction_grade",
            "grade":parsed.as_ref().ok().map(|x|extraction_grade(x,lines)),
            "expected_claims":lines.len(),"extraction":parsed.as_ref().ok(),"malformed":parsed.is_err(),
            "failure":parsed.as_ref().err()}),
        );
        if let Ok(parsed) = parsed {
            lab.store
                .save_graph_claims(&source, &cfg.extraction.capability_version, parsed)
                .unwrap();
        }
        objects.push(object);
    }
    let stop = AtomicBool::new(false);
    let provider = OpenAiGraph::for_project(p.ai, &identity).unwrap();
    let provider = spending::Embedding(budget, &provider);
    let index = lab
        .store
        .reconcile_graph_index(
            &project,
            "",
            &provider,
            &IndexBudget {
                max_objects: 2,
                max_requests: 2,
                max_input_tokens: 30_000,
                max_cost_microusd: Some(INDEX_BUDGET),
                rate: Some(cfg.embedding.rate),
            },
            &stop,
        )
        .await;
    let Ok(index) = index else {
        journal.append(
            json!({"case":case.id,"stage":"embedding","state":"failed","reservation_held":true}),
        );
        return Err(Failure::UnknownAttempt);
    };
    journal.append(json!({"case":case.id,"stage":"embedding","report":index}));
    // Any missing or ambiguous metering stops further billable calls.
    if !index.failures.is_empty() || index.unmetered_requests != 0 || budget.stop_reason().is_some()
    {
        return Err(Failure::UnknownAttempt);
    }
    let discovery = lab
        .store
        .discover_graph_candidates(&project, &objects[0], &Default::default(), &stop)
        .unwrap();
    let order: BTreeMap<_, _> = discovery
        .candidates
        .iter()
        .filter(|c| c.pair.focus.claim.is_some() && c.pair.other.claim.is_some())
        .enumerate()
        .map(|(i, c)| {
            (
                (
                    c.pair.focus.claim.as_ref().unwrap().clone(),
                    c.pair.other.claim.as_ref().unwrap().clone(),
                ),
                i + 1,
            )
        })
        .collect();
    let mut candidates = lab
        .store
        .classification_inputs(&discovery, BENCHMARK_POLICY)
        .unwrap();
    let mut ranked = BTreeMap::<(usize, usize), Vec<(String, usize)>>::new();
    let mut stable = BTreeSet::new();
    for candidate in &mut candidates {
        let pair = (
            slot(&candidate.a.claim, &case.a),
            slot(&candidate.b.claim, &case.b),
        );
        let rank = order[&(candidate.pair.a.0.clone(), candidate.pair.b.0.clone())];
        // Stable audit sampling keys without disclosing draft labels.
        candidate.pair.id = fingerprint(&(
            BENCHMARK_POLICY,
            case.id,
            &candidate.a.claim.anchors,
            &candidate.b.claim.anchors,
            rank,
        ));
        assert!(stable.insert(candidate.pair.id.clone()));
        if let (Some(a), Some(b)) = pair {
            ranked
                .entry((a, b))
                .or_default()
                .push((candidate.pair.id.clone(), rank));
        }
    }
    let mut pairs = BTreeMap::new();
    let mut ranks = BTreeMap::new();
    for (key, values) in ranked {
        if let [(id, rank)] = values.as_slice() {
            pairs.insert(id.clone(), key);
            ranks.insert(key, *rank);
        }
    }
    candidates.sort_by_key(|c| order[&(c.pair.a.0.clone(), c.pair.b.0.clone())]);
    let truncated = candidates.len() > LIMIT;
    candidates.truncate(LIMIT);
    if truncated {
        for input in &mut candidates {
            input.coverage.partial_budget = true;
        }
    }
    let aligned_scheduled = candidates
        .iter()
        .filter(|candidate| pairs.contains_key(&candidate.pair.id))
        .count();
    journal.append(json!({"case":case.id,"stage":"retrieval","claim_pairs_nominated":order.len(),
        "draft_pairs":case.a.len()*case.b.len(),"draft_pairs_aligned_and_scheduled":aligned_scheduled,
        "unmapped_scheduled_pairs":candidates.len()-aligned_scheduled,
        "claim_pairs_scheduled":candidates.len(),"candidate_limit_truncated":truncated,
        "partial_budget":discovery.partial_budget,"partial_claims":discovery.partial_claims,"missing_vectors":discovery.missing_vectors}));
    drop(lab);
    // Both SQLite connection and application owner have closed. Do not clone an
    // uncheckpointed store, since the arms must start from the same source state.
    assert!(fs::metadata(format!("{}-wal", file.display())).map_or(true, |m| m.len() == 0));
    Ok(Prepared {
        file,
        project,
        candidates,
        pairs,
        ranks,
    })
}

async fn run_arm(
    root: &Path,
    case: &Case<'_>,
    prep: &Prepared,
    arm: Arm,
    p: &BenchProviders<'_>,
    budget: &Budget,
    pilot: bool,
    journal: &mut Journal,
) -> Result<(Vec<Row>, usize), Failure> {
    let mut rows: BTreeMap<_, _> = (0..case.a.len())
        .flat_map(|a| (0..case.b.len()).map(move |b| ((a, b), prototype(case, a, b))))
        .collect();
    for (key, rank) in &prep.ranks {
        rows.get_mut(key).unwrap().rank = Some(*rank);
    }
    if prep.candidates.is_empty() {
        return Ok((rows.into_values().collect(), 0));
    }
    let path = root.join(format!("{}-{arm:?}.sqlite", case.id));
    fs::copy(&prep.file, &path).expect("clone prepared isolated project");
    let lab = Lab {
        store: CaptureStore::open(&path).unwrap(),
    };
    let stop = AtomicBool::new(false);
    let policy = policy(arm, None, pilot);
    let run = lab
        .store
        .begin_semantic_run(
            &format!("quality/{}/{arm:?}", case.id),
            &prep.project,
            &prep.candidates,
            prep.candidates[0].coverage.clone(),
            &policy,
            p.one.descriptor(),
            p.two.descriptor(),
        )
        .unwrap();
    let classified = classify_arm(&lab, &run, arm, p.one, p.two, &stop)
        .await
        .map_err(|_| Failure::UnknownAttempt)?;
    if budget.stop_reason().is_some() {
        return Err(Failure::UnknownAttempt);
    }
    journal.append(json!({"case":case.id,"arm":arm,"stage":"classified","accounting":classified.accounting,
        "charged_microusd":classified.budget_charged_microusd,"audit":audit_metrics(&classified.observations)}));
    if classified
        .accounting
        .iter()
        .any(|a| a.estimated || a.failure == Some(Failure::CostOverrun))
    {
        return Err(Failure::UnknownAttempt);
    }
    let mut extra_verified = 0;
    for observation in &classified.observations {
        let id = &observation.input.pair.id;
        let row = prep.pairs.get(id).and_then(|key| rows.get_mut(key));
        let mut result = None;
        if observation.failure.is_none() && observation.effective.is_some() {
            result = Some(
                lab.store
                    .verify_relation(&run, id, Some(p.verifier), &stop)
                    .await
                    .unwrap(),
            );
            let attempts = lab
                .store
                .verification_attempts(&prep.project, &run, id)
                .unwrap();
            journal.append(json!({"case":case.id,"arm":arm,"candidate":id,"stage":"verification","attempts":attempts,
                "status":result.as_ref().map(|r|r.status),"reason":result.as_ref().map(|r|r.reason)}));
            if budget.stop_reason().is_some()
                || attempts
                    .iter()
                    .any(|a| matches!(a.state.as_str(), "uncertain" | "overrun"))
            {
                return Err(Failure::UnknownAttempt);
            }
        }
        let persisted = result
            .as_ref()
            .and_then(|o| o.edge.as_ref())
            .filter(|e| e.status == Status::Verified)
            .map(|e| Label::Relation {
                kind: e.kind,
                direction: e.direction,
            });
        journal.append(json!({"case":case.id,"arm":arm,"stage":"candidate_decision",
            "slots":prep.pairs.get(id),"observation":observation,"verification":result.as_ref().map(|r| &r.edge)}));
        if let Some(row) = row {
            row.scheduled = true;
            row.s1 = label(observation.one.as_ref());
            row.s2 = label(observation.two.as_ref());
            row.predicted = label(observation.effective.as_ref());
            row.classification_failure = observation.failure;
            row.persisted = persisted;
            row.verifier_status = result.as_ref().map(|r| r.status);
            row.verifier_reason = result.as_ref().map(|r| r.reason);
            apply_audit(row, observation);
        } else {
            extra_verified += usize::from(persisted.is_some());
        }
    }
    let final_report = lab.store.semantic_report(&run).unwrap();
    journal.append(json!({"case":case.id,"arm":arm,"stage":"spend","charged_microusd":final_report.budget_charged_microusd,
        "requests":final_report.requests,"extra_verified":extra_verified}));
    Ok((rows.into_values().collect(), extra_verified))
}
fn apply_audit(row: &mut Row, o: &Observation) {
    row.audit = o.route.as_ref().and_then(|route| route.sample.clone());
    row.audit_only = o
        .route
        .as_ref()
        .is_some_and(|r| r.reasons == [EscalationReason::NegativeAudit]);
    row.exact_recovery = row.audit_only
        && row.s1 == Some(Label::NO_RELATION)
        && row.gold != Label::NO_RELATION
        && row.s2 == Some(row.gold)
        && row.persisted == Some(row.gold);
}

#[test]
#[ignore = "billable; one isolated provisional development run up to $5 with explicit approval"]
fn p6a_quality_live() {
    assert_eq!(
        std::env::var("ARTHUR_CG2_QUALITY_APPROVAL").as_deref(),
        Ok("cg2-quality-development-once-5-usd")
    );
    let dataset = cases();
    let cfg = config();
    assert!(
        verifier_receipt_matches(&cfg),
        "the scoped smoke operation receipt does not match the configured verifier"
    );
    let revision = std::env::var("ARTHUR_CG2_QUALITY_REVISION").expect("checked-out commit SHA");
    assert!(revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()));
    Budget::validate_config(&cfg);
    let selected = pilot_first(&dataset);
    let folder =
        PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALITY_RUN_DIR").expect("fresh output path"));
    let credential_file =
        PathBuf::from(std::env::var_os("ARTHUR_P6A_ENV_FILE").expect("private credential file"));
    let (key, drex_key) = dotenv(&credential_file).expect("private credentials required");
    new_run_directory(APPROVAL, &folder).expect("fresh private benchmark directory");
    let mut journal = Journal(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(folder.join("events.jsonl"))
            .unwrap(),
    );
    let budget = Budget::new(&folder);
    journal.append(json!({"state":"started","authorized_ceiling_microusd":spending::CEILING,
        "dataset_sha256":crate::graph_v2::benchmark::digest(CASES.as_bytes()),
        "repository_revision":revision,"smoke_verifier_operation":verifier_operation_key(&cfg),
        "model_config_hash":fingerprint(&CONFIG),"label_status":"provisional_synthetic_draft",
        "calibration":"none_conservative_routing","scenario_order":selected.iter().map(|c|c.id).collect::<Vec<_>>(),
        "ontology":ONTOLOGY_VERSION}));
    let secret_store = Arc::new(MemorySecretStore::default());
    secret_store.set(ProviderId::OpenAi, &key).unwrap();
    let ai = AiService::new(
        AiConfigStore::new(folder.join("ai.json")),
        secret_store,
        None,
    );
    let secret = ai.named_graph_credential("openai").unwrap();
    let extractor = OpenAiSemantic::evaluation(cfg.extraction.clone(), secret.clone()).unwrap();
    let one = Drex::new(Arc::new(Key(drex_key))).unwrap();
    let two = OpenAiSemantic::evaluation(cfg.s2.clone(), secret.clone()).unwrap();
    let verifier = Independent {
        desc: cfg.verification.clone(),
        transport: OpenAiSemantic::evaluation(cfg.verification.clone(), secret).unwrap(),
        accepted: AtomicBool::new(true),
    };
    let one = spending::Classifier(&budget, &one, "system_one");
    let two = spending::Classifier(&budget, &two, "system_two");
    let verifier = spending::Verifying(&budget, &verifier);
    let providers = BenchProviders {
        ai: &ai,
        extractor: &extractor,
        one: &one,
        two: &two,
        verifier: &verifier,
    };
    run(async {
        let mut results: [Vec<Row>; 4] = std::array::from_fn(|_| Vec::new());
        let mut extras = [0; 4];
        let mut completed = 0;
        let mut stop_reason = "full_corpus";
        'cases: for case in &selected {
            budget.scope(case.id, None);
            let prep = match prepare(&folder, case, &budget, &cfg, &providers, &mut journal).await {
                Ok(prep) => prep,
                Err(reason) => {
                    stop_reason = budget.stop_reason().unwrap_or("preparation_failure");
                    journal.append(json!({"state":"stopped","case":case.id,"reason":reason,"stop":stop_reason}));
                    break;
                }
            };
            let mut paired = Vec::with_capacity(4);
            for arm in ARMS {
                budget.scope(case.id, Some(arm));
                let (rows, extra) = match run_arm(
                    &folder,
                    case,
                    &prep,
                    arm,
                    &providers,
                    &budget,
                    PILOT.contains(&case.id),
                    &mut journal,
                )
                .await
                {
                    Ok(result) => result,
                    Err(reason) => {
                        stop_reason = budget.stop_reason().unwrap_or("arm_failure");
                        journal.append(json!({"state":"stopped","case":case.id,"arm":arm,
                            "reason":reason,"stop":stop_reason}));
                        break 'cases;
                    }
                };
                journal.append(json!({"case":case.id,"arm":arm,"stage":"pair_results",
                    "extra_verified":extra,"rows":rows}));
                paired.push((rows, extra));
            }
            journal.append(json!({"state":"paired_scenario_complete","case":case.id}));
            for (idx, (rows, extra)) in paired.into_iter().enumerate() {
                results[idx].extend(rows);
                extras[idx] += extra;
            }
            completed += 1;
        }
        for (idx, arm) in ARMS.into_iter().enumerate() {
            journal.append(
                json!({"state":"scored","arm":arm,"metrics":metrics(&results[idx],extras[idx])}),
            );
        }
        journal.append(json!({"state":"finished","stop":stop_reason,
            "completed_scenarios":completed,"completed_pairs":results[0].len(),
            "planned_scenarios":selected.len()}));
    });
}

fn pilot_first<'a>(dataset: &'a [Case<'a>]) -> Vec<&'a Case<'a>> {
    let mut selected: Vec<_> = dataset.iter().collect();
    selected.sort_by_key(|case| !PILOT.contains(&case.id));
    selected
}

#[test]
fn quality_corpus_and_budget_are_bounded_and_cover_all_kinds() {
    let data = cases();
    assert_eq!(data.len(), 56);
    assert_eq!(
        data.iter().map(|c| c.a.len() * c.b.len()).sum::<usize>(),
        60
    );
    for kind in RelationKind::ALL {
        assert_eq!(
            data.iter()
                .filter(|c| matches!(c.gold,Label::Relation{kind:k,..} if k==kind))
                .count(),
            6
        );
    }
    for language in ["en", "bg", "mixed"] {
        assert!(data.iter().filter(|c| c.language == language).count() >= 16);
    }
    let cfg = config();
    Budget::validate_config(&cfg);
    assert!(pilot_first(&data)[..PILOT.len()]
        .iter()
        .all(|case| PILOT.contains(&case.id)));
    assert!(policy(Arm::D, None, true).valid());
    assert!(policy(Arm::D, None, true).calibration.is_none());
    assert_eq!(
        data.iter().filter(|case| PILOT.contains(&case.id)).count(),
        PILOT.len()
    );
    println!("verifier operation key {}", verifier_operation_key(&cfg));
    println!("Drex descriptor key {}", graph_drex::descriptor().key());
    assert!(
        !verifier_receipt_matches(&cfg),
        "legacy verifier receipt must not qualify the new wire or policy"
    );
    let mut different = config();
    different.verification.revision = Some("different-model".into());
    assert!(!verifier_receipt_matches(&different));
}

struct Scripted {
    descriptor: Descriptor,
    choice: Label,
    calls: std::sync::atomic::AtomicUsize,
}
impl Provider for Scripted {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn classify<'a>(
        &'a self,
        request: &'a classification::Request,
    ) -> crate::async_util::BoxFuture<'a, Result<Completion, ProviderFailure>> {
        use classification::{AnchorRef, Answer, Outcome, Side};
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::Relaxed);
            let answers: Vec<_> = request
                .inputs
                .iter()
                .map(|input| {
                    let (kind, dir) = match self.choice {
                        Label::Relation { kind, direction } => (Some(kind), Some(direction)),
                        _ => (None, None),
                    };
                    let evidence = if self.descriptor.reasoning && kind.is_some() {
                        [(Side::A, &input.a), (Side::B, &input.b)]
                            .into_iter()
                            .flat_map(|(side, c)| {
                                (0..c.claim.anchors.len()).map(move |index| AnchorRef {
                                    side,
                                    context: false,
                                    index,
                                })
                            })
                            .collect()
                    } else {
                        vec![]
                    };
                    Answer {
                        drex_scores: None,
                        reading: None,
                        candidate_id: input.pair.id.clone(),
                        outcome: if kind.is_some() {
                            Outcome::Relation
                        } else {
                            Outcome::NoRelation
                        },
                        kind,
                        direction: dir,
                        evidence,
                        applicability: vec![],
                        confidence: Some(0.99),
                        uncertainties: vec![],
                        competing_kinds: BTreeSet::new(),
                        reason: classification::Reason::PredicateSatisfied,
                    }
                })
                .collect();
            Ok(Completion {
                bytes: json!({"answers":answers}).to_string().into_bytes(),
                reported_model: self.descriptor.revision.clone().unwrap(),
                input_tokens: Some(80),
                output_tokens: Some(20),
            })
        })
    }
}
struct FixtureVerifier(Descriptor);
impl Verifier for FixtureVerifier {
    fn descriptor(&self) -> &Descriptor {
        &self.0
    }
    fn qualified_for(&self, policy: &str) -> bool {
        policy == verification::POLICY
    }
    fn assess<'a>(
        &'a self,
        request: &'a verification::Request,
    ) -> verification::VerificationFuture<'a> {
        Box::pin(async move {
            let (kind, direction, evidence) = verification::proposal(&request.observation).unwrap();
            let assessment = json!({"attempt":request.attempt,"kind":kind,"direction":direction,
                "predicate":"satisfied","applicability":"satisfied","primary":"satisfied","independent":Label::Relation{kind,direction},"roles":verification::RoleAssessment::for_relation(kind,direction),
                "proof":crate::graph_v2::semantic_contract::SemanticProof::fixture(&request.observation.input,kind,direction,&evidence),"evidence":evidence,"reason":"grounded"});
            Ok(Completion {
                bytes: assessment.to_string().into_bytes(),
                reported_model: "verifier-fixture.1".into(),
                input_tokens: Some(60),
                output_tokens: Some(20),
            })
        })
    }
}

#[test]
fn quality_four_arms_include_an_audit_only_false_negative_recovery_through_p4() {
    use crate::storage::graph_v2_classification::tests::{descriptor, pair_inputs};
    let positive = Label::Relation {
        kind: RelationKind::Duplicates,
        direction: Direction::Symmetric,
    };
    for arm in ARMS {
        let lab = Lab::new();
        let (project, mut inputs) = pair_inputs(&lab, 0);
        let one = Scripted {
            descriptor: descriptor("one", false, ExecutionMode::Local),
            choice: Label::NO_RELATION,
            calls: Default::default(),
        };
        let two = Scripted {
            descriptor: descriptor("two", true, ExecutionMode::Local),
            choice: positive,
            calls: Default::default(),
        };
        let mut verifier = descriptor("independent-fixture", true, ExecutionMode::Local);
        verifier.revision = Some("verifier-fixture.1".into());
        let verifier = FixtureVerifier(verifier);
        let cal = Calibration {
            descriptor: one.descriptor.key(),
            version: "fixture-only".into(),
            low_risk_min: 0.9,
            negative_min: 0.95,
            bins: vec![(0.0, 0.99)],
            drex_selective: None,
        };
        let policy = policy(arm, Some(&cal), true);
        for input in &mut inputs {
            input.policy_version = policy.version.clone();
        }
        let run_id = lab
            .store
            .begin_semantic_run(
                "quality/scripted",
                &project,
                &inputs,
                inputs[0].coverage.clone(),
                &policy,
                &one.descriptor,
                &two.descriptor,
            )
            .unwrap();
        let stop = AtomicBool::new(false);
        let report = run(classify_arm(&lab, &run_id, arm, &one, &two, &stop)).unwrap();
        let o = &report.observations[0];
        assert_eq!(
            one.calls.load(Ordering::Relaxed),
            usize::from(arm != Arm::B)
        );
        assert_eq!(
            two.calls.load(Ordering::Relaxed),
            usize::from(matches!(arm, Arm::B | Arm::D))
        );
        assert_eq!(
            o.route.as_ref().and_then(|r| r.sample.as_ref()).is_some(),
            arm == Arm::D
        );
        let verified =
            run(lab
                .store
                .verify_relation(&run_id, &o.input.pair.id, Some(&verifier), &stop))
            .unwrap();
        if matches!(arm, Arm::B | Arm::D) {
            assert_eq!(verified.status, Status::Verified);
            assert_eq!(verified.edge.unwrap().kind, RelationKind::Duplicates);
        } else {
            assert_eq!(verified.reason, Reason::NoRelation);
        }
        if arm == Arm::D {
            assert_eq!(
                o.route.as_ref().unwrap().reasons,
                [EscalationReason::NegativeAudit]
            );
            let mut row = prototype(&cases()[0], 0, 0);
            row.s1 = Some(Label::NO_RELATION);
            row.s2 = Some(positive);
            row.persisted = Some(positive);
            apply_audit(&mut row, o);
            assert!(row.exact_recovery);
            assert_eq!(metrics(&[row], 0)["exact_verified_audit_recoveries"], 1);
        }
    }
}

#[test]
fn quality_arm_a_keeps_drex_judgement_separate_from_native_verifier_context() {
    use crate::storage::graph_v2_classification::tests::{descriptor, pair_inputs};
    let lab = Lab::new();
    let (project, mut inputs) = pair_inputs(&lab, 0);
    let choice = Label::Relation {
        kind: RelationKind::Duplicates,
        direction: Direction::Symmetric,
    };
    let one = Scripted {
        descriptor: descriptor("one", false, ExecutionMode::Local),
        choice,
        calls: Default::default(),
    };
    let two = Scripted {
        descriptor: descriptor("two", true, ExecutionMode::Local),
        choice,
        calls: Default::default(),
    };
    let cal = Calibration {
        descriptor: one.descriptor.key(),
        version: "fixture-only".into(),
        low_risk_min: 0.9,
        negative_min: 0.95,
        bins: vec![(0.0, 0.99)],
        drex_selective: None,
    };
    let policy = policy(Arm::A, Some(&cal), true);
    inputs[0].policy_version = policy.version.clone();
    let id = lab
        .store
        .begin_semantic_run(
            "quality/scripted-A",
            &project,
            &inputs,
            inputs[0].coverage.clone(),
            &policy,
            &one.descriptor,
            &two.descriptor,
        )
        .unwrap();
    let stop = AtomicBool::new(false);
    let result = run(classify_arm(&lab, &id, Arm::A, &one, &two, &stop)).unwrap();
    let obs = &result.observations[0];
    assert!(obs.one.as_ref().unwrap().judgement.evidence.is_empty());
    assert!(!obs
        .effective
        .as_ref()
        .unwrap()
        .judgement
        .evidence
        .is_empty());
    assert!(lab
        .store
        .claim_relation_groups(&project, "", 16)
        .unwrap()
        .groups
        .is_empty());
    let mut descriptor = descriptor("independent-fixture", true, ExecutionMode::Local);
    descriptor.revision = Some("verifier-fixture.1".into());
    let verified = run(lab.store.verify_relation(
        &id,
        &obs.input.pair.id,
        Some(&FixtureVerifier(descriptor)),
        &stop,
    ))
    .unwrap();
    assert_eq!(verified.status, Status::Verified);
}

#[test]
#[ignore = "offline replay; supply the original private synthetic benchmark JSONL"]
fn quality_replay_saved_benchmark_failures() {
    use crate::graph_v2::verification::Assessment;
    let source = std::env::var_os("ARTHUR_CG2_REPLAY_EVENTS").expect("original events.jsonl path");
    let data = cases();
    let events: Vec<Value> = fs::read_to_string(source)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        events[0]["repository_revision"].as_str().unwrap().get(..7),
        Some("680c6a1")
    );
    let mut false_verified = 0;
    let mut vetoes = BTreeSet::new();
    let mut scripted_disagreements = 0;
    let mut malformed = Vec::new();
    let mut unscheduled = BTreeSet::new();
    let mut failed_extractions = BTreeSet::new();
    let mut unsupported_negative_overrides = BTreeSet::new();
    let mut semantic_failures = BTreeMap::<String, usize>::new();
    for event in &events {
        let case_id = event["case"].as_str().unwrap_or("");
        match event["stage"].as_str() {
            Some("verification") => {
                for attempt in event["attempts"].as_array().unwrap() {
                    if attempt["usage"]["failure"] == "malformed" {
                        assert_eq!(attempt["state"], "finished");
                        assert_eq!(event["status"], "deferred");
                        malformed.push(attempt["usage"]["output_tokens"].as_u64().unwrap());
                    }
                }
            }
            Some("extraction_grade") if event["malformed"] == true => {
                failed_extractions.insert((case_id, event["side"].as_u64().unwrap()));
            }
            Some("pair_results") if event["arm"] == "A" => {
                for row in event["rows"].as_array().unwrap() {
                    let gold: Label = serde_json::from_value(row["gold"].clone()).unwrap();
                    if row["scheduled"] == false && gold != Label::NO_RELATION {
                        unscheduled.insert(case_id);
                    }
                }
            }
            Some("candidate_decision") => {
                let mut observation: Observation =
                    serde_json::from_value(event["observation"].clone()).unwrap();
                if let Some(failure) = observation.failure {
                    assert_eq!(failure, Failure::Malformed);
                    *semantic_failures
                        .entry(event["arm"].as_str().unwrap().to_owned())
                        .or_default() += 1;
                    observation.decide();
                    assert!(!observation.awaiting_verification && observation.effective.is_none());
                }
                let Some(slots) = event["slots"].as_array() else {
                    continue;
                };
                let case = data.iter().find(|case| case.id == case_id).unwrap();
                let gold = case.gold(
                    slots[0].as_u64().unwrap() as usize,
                    slots[1].as_u64().unwrap() as usize,
                );
                if gold != Label::NO_RELATION
                    && label(observation.one.as_ref()) == Some(gold)
                    && label(observation.effective.as_ref()) == Some(Label::NO_RELATION)
                {
                    observation.decide();
                    if observation.effective.is_none() {
                        unsupported_negative_overrides
                            .insert((case_id, event["arm"].as_str().unwrap()));
                    }
                }
                if event["verification"]["status"] != "verified" {
                    continue;
                }
                let mut prior: Assessment =
                    serde_json::from_value(event["verification"]["assessment"].clone()).unwrap();
                let proposed = Label::Relation {
                    kind: prior.kind,
                    direction: prior.direction,
                };
                if proposed == gold {
                    continue;
                }
                false_verified += 1;
                assert!(prior.independent.is_none());
                let request = verification::Request {
                    attempt: prior.attempt.clone(),
                    policy: verification::POLICY,
                    rubric: verification::rubric(prior.kind),
                    observation,
                };
                let old = serde_json::to_vec(&prior).unwrap();
                assert!(verification::assess(&request, &old).is_err());
                prior.independent = Some(proposed);
                prior.roles = Some(verification::RoleAssessment::for_relation(
                    prior.kind,
                    prior.direction,
                ));
                let status = verification::assess(&request, &serde_json::to_vec(&prior).unwrap())
                    .unwrap()
                    .0;
                if status == Status::Rejected {
                    vetoes.insert((case_id, event["arm"].as_str().unwrap()));
                }
                // The right reference label without independent evidence is
                // insufficient to close the original proposal.
                let (outcome, kind, direction) = match gold {
                    Label::Relation { kind, direction } => {
                        ("relation", Some(kind), Some(direction))
                    }
                    Label::NoRelation {} => ("no_relation", None, None),
                };
                let wire = json!({"outcome":outcome,"kind":kind,"direction":direction,
                    "applicability":"satisfied","evidence":[],"proof":null,
                    "roles":verification::RoleAssessment::for_relation(prior.kind,prior.direction)});
                let normalized = verifier_wire::normalize(
                    &serde_json::to_vec(&json!({"assessment":wire})).unwrap(),
                    &request,
                )
                .unwrap();
                assert_eq!(
                    verification::assess(&request, &normalized).unwrap().0,
                    Status::Suggested
                );
                scripted_disagreements += 1;
            }
            _ => {}
        }
    }
    assert_eq!(malformed.len(), 67);
    assert_eq!(
        (malformed.iter().min(), malformed.iter().max()),
        (Some(&145), Some(&242))
    );
    assert_eq!(
        semantic_failures,
        BTreeMap::from([("B".into(), 9), ("C".into(), 6), ("D".into(), 9)])
    );
    assert_eq!(false_verified, 12);
    assert_eq!(scripted_disagreements, false_verified);
    assert!(
        vetoes.contains(&("07", "A"))
            && vetoes.contains(&("51", "C"))
            && vetoes.contains(&("51", "D"))
    );
    assert_eq!(unscheduled, BTreeSet::from(["05", "30", "35", "38"]));
    assert_eq!(failed_extractions, BTreeSet::from([("05", 1), ("38", 1)]));
    assert_eq!(
        unsupported_negative_overrides,
        BTreeSet::from([("18", "C"), ("16", "D"), ("17", "D")])
    );
    println!("saved replay hard vetoes: {vetoes:?}; unsupported negative overrides now unresolved: {unsupported_negative_overrides:?}");
}
