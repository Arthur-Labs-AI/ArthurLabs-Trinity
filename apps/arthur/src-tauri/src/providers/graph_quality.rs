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

fn policy(arm: Arm, calibration: &Calibration, pilot: bool) -> Policy {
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
        calibration: Some(calibration.clone()),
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
fn projected(cfg: &Config, n: usize) -> u64 {
    let extract = cfg
        .extraction
        .reserve(cfg.extraction.max_input_bytes)
        .unwrap()
        * 2;
    (extract
        + INDEX_BUDGET
        + ARMS
            .into_iter()
            .map(|arm| arm_budget(cfg, arm))
            .sum::<u64>())
        * n as u64
}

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    dataset_sha256: String,
    reviewers: [String; 2],
    adjudication: String,
    reviewed_cases: BTreeSet<String>,
    checks: BTreeMap<String, [Vec<ClaimCheck>; 2]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimCheck {
    polarity: crate::graph_v2::claims::Polarity,
    modality: crate::graph_v2::claims::Modality,
    required_qualifiers: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CalibrationFile {
    observations_sha256: String,
    source_ids: BTreeSet<String>,
    calibration: Calibration,
}
fn review_ok(review: &Review, dataset: &[Case<'_>]) -> bool {
    review.dataset_sha256 == crate::graph_v2::benchmark::digest(CASES.as_bytes())
        && review.reviewers.iter().all(|id| !id.trim().is_empty())
        && review.reviewers[0].trim() != review.reviewers[1].trim()
        && !review.adjudication.trim().is_empty()
        && review.reviewed_cases == dataset.iter().map(|case| case.id.to_owned()).collect()
        && review.checks.len() == dataset.len()
        && dataset.iter().all(|case| {
            review.checks.get(case.id).is_some_and(|checks| {
                checks.iter().zip([&case.a, &case.b]).all(|(rows, lines)| {
                    rows.len() == lines.len()
                        && rows.iter().zip(lines).all(|(row, line)| {
                            row.required_qualifiers
                                .iter()
                                .all(|q| !q.trim().is_empty() && line.contains(q))
                        })
                })
            })
        })
}
fn calibration_ok(file: &CalibrationFile, dataset: &[Case<'_>]) -> bool {
    file.source_ids.len() >= 16
        && dataset.iter().all(|case| {
            !file.source_ids.contains(case.id)
                && !file.source_ids.contains(&format!("dev-{}", case.id))
        })
        && file.observations_sha256.len() == 64
        && file
            .observations_sha256
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
        && file
            .calibration
            .probability(&graph_drex::descriptor(), Some(1.0))
            .is_some()
        && file.calibration.negative_min > 0.5
        && policy(Arm::D, &file.calibration, false).valid()
}
fn verifier_operation_key(cfg: &Config) -> String {
    fingerprint(&(
        verification::POLICY,
        verification::SYSTEM_INSTRUCTIONS,
        VERIFIER_INSTRUCTIONS,
        verifier_schema(),
        &cfg.verification,
        include_str!("graph_semantic.rs"),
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

fn extraction_grade(value: &Extraction, lines: &[&str], checks: &[ClaimCheck]) -> Value {
    let mut slots = BTreeMap::<usize, Vec<&Claim>>::new();
    for claim in &value.claims {
        if let Some(index) = slot(claim, lines) {
            slots.entry(index).or_default().push(claim);
        }
    }
    let mut matched = 0;
    let mut faithful = 0;
    let mut fully_anchored = 0;
    for (index, expected) in checks.iter().enumerate() {
        if let Some([claim]) = slots.get(&index).map(Vec::as_slice) {
            matched += 1;
            fully_anchored += usize::from(
                claim
                    .anchors
                    .iter()
                    .any(|span| span.quote.trim() == lines[index].trim()),
            );
            if claim.modality == expected.modality
                && claim.polarity == expected.polarity
                && expected
                    .required_qualifiers
                    .iter()
                    .all(|q| claim.qualifiers().any(|s| s.quote.contains(q)))
            {
                faithful += 1;
            }
        }
    }
    json!({"status":value.status,"expected_claims":checks.len(),"output_claims":value.claims.len(),
        "unique_slots":matched,"exact_sentence_anchors":fully_anchored,"modality_polarity_qualifier_matches":faithful})
}

fn benchmark_cutoffs(pilot: bool) -> (&'static str, u64) {
    if pilot {
        ("cg2-quality-pilot-14-usd", 14_000_000)
    } else {
        ("cg2-quality-full-65-usd", 65_000_000)
    }
}

fn reserve_extraction(journal: &mut Journal, cfg: &Config, id: &str) {
    journal.reserve(
        "extraction",
        id,
        cfg.extraction
            .reserve(cfg.extraction.max_input_bytes)
            .unwrap(),
    );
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
    checks: &[Vec<ClaimCheck>; 2],
    cfg: &Config,
    p: &BenchProviders<'_>,
    journal: &mut Journal,
) -> Prepared {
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
        reserve_extraction(journal, cfg, &attempt);
        let response = checked_usage(
            journal,
            "extraction",
            &attempt,
            &cfg.extraction,
            p.extractor.send(&wire, &attempt).await,
        );
        assert!(
            response.input_tokens.is_some() && response.output_tokens.is_some(),
            "unmetered extraction; stop benchmark"
        );
        let parsed = extraction(&response.bytes, source.snapshot());
        journal.append(json!({"case":case.id,"side":side,"stage":"extraction_grade",
            "grade":parsed.as_ref().map(|x|extraction_grade(x,lines,&checks[side])),"malformed":parsed.is_none()}));
        if let Some(parsed) = parsed {
            lab.store
                .save_graph_claims(&source, &cfg.extraction.capability_version, parsed)
                .unwrap();
        }
        objects.push(object);
    }
    let stop = AtomicBool::new(false);
    journal.reserve(
        "embedding",
        &format!("quality/{}/embedding", case.id),
        INDEX_BUDGET,
    );
    let provider = OpenAiGraph::for_project(p.ai, &identity).unwrap();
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
        panic!("embedding transport or store failure; stop the benchmark");
    };
    journal.append(json!({"case":case.id,"stage":"embedding","report":index}));
    // Any missing or ambiguous metering stops further billable calls.
    assert!(index.failures.is_empty() && index.unmetered_requests == 0);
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
    journal.append(json!({"case":case.id,"stage":"retrieval","claim_pairs_nominated":order.len(),
        "claim_pairs_scheduled":candidates.len(),"candidate_limit_truncated":truncated,
        "partial_budget":discovery.partial_budget,"partial_claims":discovery.partial_claims,"missing_vectors":discovery.missing_vectors}));
    drop(lab);
    // Both SQLite connection and application owner have closed. Do not clone an
    // uncheckpointed store, since the arms must start from the same source state.
    assert!(fs::metadata(format!("{}-wal", file.display())).map_or(true, |m| m.len() == 0));
    Prepared {
        file,
        project,
        candidates,
        pairs,
        ranks,
    }
}

async fn run_arm(
    root: &Path,
    case: &Case<'_>,
    prep: &Prepared,
    arm: Arm,
    p: &BenchProviders<'_>,
    calibration: &Calibration,
    pilot: bool,
    journal: &mut Journal,
) -> (Vec<Row>, usize) {
    let mut rows: BTreeMap<_, _> = (0..case.a.len())
        .flat_map(|a| (0..case.b.len()).map(move |b| ((a, b), prototype(case, a, b))))
        .collect();
    for (key, rank) in &prep.ranks {
        rows.get_mut(key).unwrap().rank = Some(*rank);
    }
    if prep.candidates.is_empty() {
        return (rows.into_values().collect(), 0);
    }
    let path = root.join(format!("{}-{arm:?}.sqlite", case.id));
    fs::copy(&prep.file, &path).expect("clone prepared isolated project");
    let lab = Lab {
        store: CaptureStore::open(&path).unwrap(),
    };
    let stop = AtomicBool::new(false);
    let policy = policy(arm, calibration, pilot);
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
        .unwrap();
    journal.append(json!({"case":case.id,"arm":arm,"stage":"classified","accounting":classified.accounting,
        "charged_microusd":classified.budget_charged_microusd,"audit":audit_metrics(&classified.observations)}));
    assert!(
        classified
            .accounting
            .iter()
            .all(|a| !a.estimated && a.failure != Some(Failure::CostOverrun)),
        "ambiguous paid completion or overrun; stop benchmark"
    );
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
            assert!(attempts
                .iter()
                .all(|a| a.state != "uncertain" && a.state != "overrun"));
        }
        let persisted = result
            .as_ref()
            .and_then(|o| o.edge.as_ref())
            .filter(|e| e.status == Status::Verified)
            .map(|e| Label::Relation {
                kind: e.kind,
                direction: e.direction,
            });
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
    (rows.into_values().collect(), extra_verified)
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
#[ignore = "future paid benchmark; separate reviewed data, calibration and exact budget approval required"]
fn p6a_quality_live() {
    // This gate precedes credential access and creation of any paid provider.
    let choice = std::env::var("ARTHUR_CG2_QUALITY_PROFILE").expect("set pilot or full");
    let pilot = match choice.as_str() {
        "pilot" => true,
        "full" => false,
        _ => panic!("unknown profile"),
    };
    let (approval, ceiling) = benchmark_cutoffs(pilot);
    assert_eq!(
        std::env::var("ARTHUR_CG2_QUALITY_APPROVAL").as_deref(),
        Ok(approval)
    );
    let dataset = cases();
    let review: Review = read_supplied("ARTHUR_CG2_QUALITY_REVIEW");
    assert!(
        review_ok(&review, &dataset),
        "independent review attestation is required for this exact corpus"
    );
    let cal: CalibrationFile = read_supplied("ARTHUR_CG2_QUALITY_CALIBRATION");
    assert!(
        calibration_ok(&cal, &dataset),
        "real disjoint measured calibration is required"
    );
    let cfg = config();
    assert!(
        verifier_receipt_matches(&cfg),
        "the scoped smoke operation receipt does not match the configured verifier"
    );
    let revision = std::env::var("ARTHUR_CG2_QUALITY_REVISION").expect("checked-out commit SHA");
    assert!(revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()));
    let selected: Vec<_> = dataset
        .iter()
        .filter(|c| !pilot || PILOT.contains(&c.id))
        .collect();
    let reserved = projected(&cfg, selected.len());
    assert!(reserved <= ceiling);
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
    // The complete fixed schedule is reserved before any provider dispatch.
    // Every arm's native run enforces its subordinate cap, with no retry.
    journal.append(json!({"state":"reserved_full_schedule","authorized_ceiling_microusd":ceiling,
        "reserved_microusd":reserved,"profile":choice,"dataset_sha256":review.dataset_sha256,
        "repository_revision":revision,"smoke_verifier_operation":verifier_operation_key(&cfg),"model_config_hash":fingerprint(&CONFIG),
        "calibration_source_sha256":cal.observations_sha256,"case_count":selected.len(),"ontology":ONTOLOGY_VERSION}));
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
        for case in selected {
            let prep = prepare(
                &folder,
                case,
                &review.checks[case.id],
                &cfg,
                &providers,
                &mut journal,
            )
            .await;
            for (idx, arm) in ARMS.into_iter().enumerate() {
                let (rows, extra) = run_arm(
                    &folder,
                    case,
                    &prep,
                    arm,
                    &providers,
                    &cal.calibration,
                    pilot,
                    &mut journal,
                )
                .await;
                journal
                    .append(json!({"case":case.id,"arm":arm,"stage":"pair_results","rows":rows}));
                results[idx].extend(rows);
                extras[idx] += extra;
            }
        }
        for (idx, arm) in ARMS.into_iter().enumerate() {
            journal.append(
                json!({"state":"scored","arm":arm,"metrics":metrics(&results[idx],extras[idx])}),
            );
        }
    });
}
fn read_supplied<T: serde::de::DeserializeOwned>(key: &str) -> T {
    let file = std::env::var_os(key).expect("required benchmark artifact path");
    serde_json::from_slice(&fs::read(file).expect("read benchmark artifact"))
        .expect("invalid benchmark artifact")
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
    assert_eq!(projected(&cfg, data.len()), 64_312_808);
    assert_eq!(projected(&cfg, PILOT.len()), 13_781_316);
    assert!(projected(&cfg, data.len()) <= benchmark_cutoffs(false).1);
    assert_eq!(
        data.iter().filter(|case| PILOT.contains(&case.id)).count(),
        PILOT.len()
    );
    println!("verifier operation key {}", verifier_operation_key(&cfg));
    println!("Drex descriptor key {}", graph_drex::descriptor().key());
    assert!(verifier_receipt_matches(&cfg));
    let mut different = config();
    different.verification.revision = Some("different-model".into());
    assert!(!verifier_receipt_matches(&different));

    let draft = Review {
        dataset_sha256: crate::graph_v2::benchmark::digest(CASES.as_bytes()),
        reviewers: [String::new(), String::new()],
        adjudication: String::new(),
        reviewed_cases: BTreeSet::new(),
        checks: BTreeMap::new(),
    };
    assert!(!review_ok(&draft, &data));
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
                "predicate":"satisfied","applicability":"satisfied","primary":"satisfied","evidence":evidence,"reason":"grounded"});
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
        };
        let policy = policy(arm, &cal, true);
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
    };
    let policy = policy(Arm::A, &cal, true);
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
