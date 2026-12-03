//! Isolated, label-blind pair-stage diagnostic. No application entry point.
use super::*;
use crate::graph_v2::claims::{ClaimExtractor, ExtractionFailure};
use crate::graph_v2::drex_calibration;

#[path = "graph_p6b_calibration.rs"]
mod calibration;
use crate::providers::{
    graph_semantic::{LUNA_MODEL, LUNA_STANDARD_INPUT, LUNA_STANDARD_OUTPUT},
    graph_smoke::adjudication::{claim_body, BoundInterpretation},
};
use crate::storage::knowledge_store::{MAX_BODY_CHARS, MAX_TITLE_CHARS};

const INPUT_VERSION: &str = "arthur.p6b.runner-input.1";
const RESULT_VERSION: &str = "arthur.p6b.runner-result.2";
const POLICY: &str = verification::LUNA_DIAGNOSTIC_ROUTING;
const MAX_CASES: usize = 80;
const MAX_PAIRS: usize = 4;
const RUN_TOKEN: &str = "approve-one-p6b-diagnostic";

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Document {
    source_id: String,
    project_id: String,
    object_id: String,
    revision_id: String,
    title: String,
    body: String,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct PairCase {
    case_id: String,
    a_source_id: String,
    b_source_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputFile {
    schema_version: String,
    objects: Vec<Document>,
    cases: Vec<PairCase>,
}

fn id(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 128
        && bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

impl InputFile {
    fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("input exceeds the runner byte limit");
        }
        let input: Self = serde_json::from_slice(bytes).map_err(|_| "invalid runner input JSON")?;
        if input.schema_version != INPUT_VERSION
            || !(1..=MAX_CASES).contains(&input.cases.len())
            || input.objects.len() > 2 * input.cases.len()
        {
            return Err("unsupported runner schema or input size");
        }
        let mut sources = BTreeMap::new();
        let mut revisions = BTreeSet::new();
        for source in &input.objects {
            if ![
                &source.source_id,
                &source.project_id,
                &source.object_id,
                &source.revision_id,
            ]
            .iter()
            .all(|value| id(value))
                || !revisions.insert((&source.project_id, &source.object_id, &source.revision_id))
                || sources.insert(&source.source_id, source).is_some()
                || source.title.trim().is_empty()
                || source.body.trim().is_empty()
                || source.title.chars().count() > MAX_TITLE_CHARS
                || source.body.chars().count() > MAX_BODY_CHARS
            {
                return Err("invalid or duplicate source");
            }
        }
        let mut cases = BTreeSet::new();
        let mut referenced = BTreeSet::new();
        for case in &input.cases {
            let a = sources.get(&case.a_source_id).ok_or("unknown A source")?;
            let b = sources.get(&case.b_source_id).ok_or("unknown B source")?;
            if !id(&case.case_id)
                || !cases.insert(&case.case_id)
                || a.project_id != b.project_id
                || a.object_id == b.object_id
            {
                return Err("invalid or duplicate case");
            }
            referenced.extend([&case.a_source_id, &case.b_source_id]);
        }
        if referenced.len() != sources.len() {
            return Err("unreferenced source");
        }
        Ok(input)
    }
}

struct LunaOperations {
    extraction: Descriptor,
    s2: Descriptor,
    verification: Descriptor,
}

fn luna_operations() -> LunaOperations {
    let descriptor = |capability: &str, reasoning, output| Descriptor {
        provider: "openai".into(),
        model: LUNA_MODEL.into(),
        revision: Some(LUNA_MODEL.into()),
        mode: ExecutionMode::Cloud,
        capability_version: capability.into(),
        reasoning,
        structured: true,
        max_batch: 1,
        max_input_bytes: INPUT_CAP as usize,
        max_output_tokens: output,
        input_microusd_per_million: LUNA_STANDARD_INPUT,
        output_microusd_per_million: LUNA_STANDARD_OUTPUT,
    };
    LunaOperations {
        extraction: descriptor("cg2.extraction.unique-quotes.luna.1", false, 2048),
        s2: descriptor("cg2.semantic.scr.luna.1", true, 4096),
        verification: descriptor("cg2.verification.scr.luna-diagnostic.1", false, 4096),
    }
}

fn drex_bound() -> u64 {
    graph_drex::descriptor()
        .reserve(graph_drex::INPUT_TOKEN_LIMIT as usize)
        .unwrap()
}

fn max_drex_requests() -> usize {
    // Large inputs can require single-pair batches.
    MAX_PAIRS
}

fn bounds(cfg: &LunaOperations) -> (u64, u64, u64) {
    let cost = |d, input, output| u64::try_from(estimated_cost(d, input, output)).unwrap();
    let extraction = cost(
        &cfg.extraction,
        INPUT_CAP,
        cfg.extraction.max_output_tokens.into(),
    );
    let reading = cost(
        &cfg.verification,
        SCR_P4_INPUT_CAP,
        SCR_P4_OUTPUT_CAP.into(),
    );
    let pair = cost(&cfg.s2, INPUT_CAP, cfg.s2.max_output_tokens.into()) + 2 * reading;
    (extraction, pair, reading)
}

fn case_ceiling(cfg: &LunaOperations) -> u64 {
    let (extraction, pair, reading) = bounds(cfg);
    2 * extraction
        + MAX_PAIRS as u64 * pair
        + (2 * EXTRACT_MAX_CLAIMS) as u64 * reading
        + max_drex_requests() as u64 * drex_bound()
}

fn routing_policy(cfg: &LunaOperations) -> Policy {
    let one = graph_drex::descriptor();
    let drex_tokens = graph_drex::INPUT_TOKEN_LIMIT + u64::from(one.max_output_tokens);
    Policy {
        version: POLICY.into(),
        seed: 2041,
        audit_ppm: BTreeMap::from([("routine".into(), 50_000)]),
        high_risk: BTreeSet::from([
            RelationKind::DependsOn,
            RelationKind::Contradicts,
            RelationKind::Supersedes,
        ]),
        calibration: None,
        previous_error_claims: BTreeSet::new(),
        max_requests: (2 * MAX_PAIRS + max_drex_requests()) as u32,
        max_tokens: MAX_PAIRS as u64
            * (2 * INPUT_CAP
                + u64::from(cfg.s2.max_output_tokens + cfg.verification.max_output_tokens))
            + max_drex_requests() as u64 * drex_tokens,
        max_cost_microusd: MAX_PAIRS as u64
            * (cfg.s2.reserve(cfg.s2.max_input_bytes).unwrap()
                + cfg
                    .verification
                    .reserve(cfg.verification.max_input_bytes)
                    .unwrap())
            + max_drex_requests() as u64 * drex_bound(),
        max_retries: 0,
    }
}

fn plan(input: &InputFile, cfg: &LunaOperations, policy: &Policy) -> Value {
    let (extraction, pair, reading) = bounds(cfg);
    let requests = input.cases.len() * (2 + MAX_PAIRS * 3 + 2 * EXTRACT_MAX_CLAIMS);
    json!({"schema_version": RESULT_VERSION, "policy": POLICY,
        "native_verification_policy":verification::LUNA_DIAGNOSTIC_POLICY,
        "verification_provenance":"same_model_blind_diagnostic","trusted_ui_eligible":false,
        "track":"preselected_pair", "routing_policy":policy,
        "drex_operation":drex_calibration::binding(),"drex_descriptor_key":graph_drex::descriptor().key(),
        "case_ids":input.cases.iter().map(|case| &case.case_id).collect::<Vec<_>>(),
        "currency":"USD", "limit_pairs_per_case":MAX_PAIRS, "automatic_retries":0,
        "max_generation_requests":requests,
        "max_system_one_requests":input.cases.len() * max_drex_requests(),
        "max_paid_requests":requests + input.cases.len() * max_drex_requests(),
        "max_input_count_requests":requests,
        "one_pair_per_case_bound_microusd":input.cases.len() as u64 * (2 * extraction + pair + 2 * reading + drex_bound()),
        "max_cost_microusd":input.cases.len() as u64 * case_ceiling(cfg),
        "provider_base":BASE, "service_tier":"default", "cache_mode":"explicit_without_breakpoints",
        "system_two_reasoning_effort":"medium", "other_luna_reasoning_effort":"none",
        "operations":{
            "extraction":{"descriptor":cfg.extraction,"input_token_limit":INPUT_CAP},
            "system_one":{"descriptor":graph_drex::descriptor(),
                "endpoint":graph_drex::ENDPOINT, "input_token_limit":graph_drex::INPUT_TOKEN_LIMIT},
            "system_two":{"descriptor":cfg.s2,"input_token_limit":INPUT_CAP},
            "independent_claim_interpretation":{"descriptor":scr_verifier_descriptor(&cfg.verification),
                "input_token_limit":SCR_P4_INPUT_CAP},
            "verification_reading_and_proof":{"descriptor":scr_verifier_descriptor(&cfg.verification),
                "input_token_limit":SCR_P4_INPUT_CAP}
        }
    })
}

fn atomic_json(path: &Path, value: &Value) {
    let pending = path.with_extension("json.pending");
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&pending)
        .unwrap();
    serde_json::to_writer(&mut file, value).unwrap();
    file.write_all(b"\n").unwrap();
    file.sync_all().unwrap();
    fs::rename(pending, path).unwrap();
    File::open(path.parent().unwrap())
        .unwrap()
        .sync_all()
        .unwrap();
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(55))
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
        .build()
        .unwrap()
}

struct Extractor<'a> {
    wire: &'a Responses<'a>,
    descriptor: &'a Descriptor,
}
impl ClaimExtractor for Extractor<'_> {
    fn version(&self) -> &str {
        &self.descriptor.capability_version
    }

    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> crate::async_util::BoxFuture<'a, Result<Extraction, ExtractionFailure>> {
        Box::pin(async move {
            let attempt = fingerprint(&(POLICY, "extraction", &snapshot.key));
            let data = json!({"title":snapshot.title,"body":snapshot.body}).to_string();
            let body = structured_body(
                self.descriptor,
                EXTRACT_INSTRUCTIONS,
                &data,
                "cg2_extraction",
                extraction_schema(),
            );
            let result = self
                .wire
                .send("extraction", &attempt, self.descriptor, &body)
                .await;
            let parsed = match result {
                Ok(response) => extraction(&response.bytes, snapshot),
                Err(error) => Err(error.reason),
            };
            self.wire
                .log(json!({"state":"extraction_parsed","attempt":attempt,
                "native_revision":snapshot.key,"status":parsed.as_ref().ok().map(|v|v.status),
                "failure":parsed.as_ref().err()}));
            parsed.map_err(|reason| match reason {
                Failure::InvalidAssessment
                | Failure::InvalidSchema
                | Failure::InvalidCitation
                | Failure::Malformed => ExtractionFailure::MalformedOutput,
                _ => ExtractionFailure::Unavailable,
            })
        })
    }
}

struct MeteredDrex<'a> {
    drex: &'a Drex,
    wire: &'a Responses<'a>,
}

impl Provider for MeteredDrex<'_> {
    fn descriptor(&self) -> &Descriptor {
        self.drex.descriptor()
    }

    fn classify<'a>(
        &'a self,
        request: &'a classification::Request,
    ) -> crate::async_util::BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(
            self.wire
                .budget
                .request("system_one", &request.id, self.descriptor(), async {
                    self.wire
                        .log(json!({"state":"dispatch_started","operation":"system_one",
                "attempt":request.id,"model":self.descriptor().model}));
                    self.drex.classify(request).await
                }),
        )
    }
}

struct DiagnosticJudge<'a> {
    // Reuse the existing two blinded SCR operations without the historical
    // bootstrap request. Native P4 reserves and pins the attempt first.
    scr: Judge<'a>,
}

impl Verifier for DiagnosticJudge<'_> {
    fn descriptor(&self) -> &Descriptor {
        &self.scr.descriptor
    }
    fn qualified_for(&self, policy: &str) -> bool {
        policy == verification::LUNA_DIAGNOSTIC_POLICY
    }
    fn assess<'a>(
        &'a self,
        request: &'a verification::Request,
    ) -> verification::VerificationFuture<'a> {
        Box::pin(async move {
            if !self.qualified_for(request.policy) {
                return Err(fail(Failure::Unsupported));
            }
            self.scr.call(request).await
        })
    }
}

async fn run_case(
    folder: &Path,
    case: &PairCase,
    documents: [&Document; 2],
    cfg: &LunaOperations,
    base: &str,
    key: ApiKey,
    drex: &Drex,
    policy: &Policy,
) -> bool {
    let budget = Budget::with_ceiling(folder, case_ceiling(cfg));
    budget.scope(&case.case_id, None);
    let wire = Responses {
        base,
        retain_replies: true,
        client: client(),
        key,
        budget: &budget,
        diagnostics: Mutex::new(journal(&folder.join("events.jsonl"))),
    };
    let lab = Lab {
        store: CaptureStore::open(&folder.join("graph.sqlite")).unwrap(),
    };
    let identity = OPTIONS[2].identity("2026-11-19T00:00:00Z".into());
    // The native graph store requires a project identity; this track never calls embeddings.
    let project = lab
        .store
        .create_graph_project("P6-B diagnostic", &identity, true)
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
    let extractor = Extractor {
        wire: &wire,
        descriptor: &cfg.extraction,
    };
    let mut objects = Vec::new();
    for (side, doc) in ["a", "b"].into_iter().zip(documents) {
        let object = lab.object(&project, "idea", &doc.title, &doc.body);
        let source = lab.store.graph_claim_source(&project, &object).unwrap();
        let snapshot = source.snapshot();
        assert!(
            (&snapshot.title, &snapshot.body) == (&doc.title, &doc.body),
            "native import changed source bytes"
        );
        let binding = json!({"side":side,"source_id":doc.source_id,"project_id":doc.project_id,
            "object_id":doc.object_id,"revision_id":doc.revision_id,"native_revision":snapshot.key});
        wire.log(json!({"state":"bound_source","binding":binding}));
        objects.push((object, binding));
    }
    let mut sources = Vec::new();
    for (object, binding) in &objects {
        let disposition = if budget.stop_reason().is_some() {
            "skipped_after_accounting_halt"
        } else {
            match lab
                .store
                .project_graph_claims(&project, object, &extractor)
                .await
            {
                Ok(_) => "published",
                Err(crate::storage::graph_v2_claims::ProjectionError::Provider(_)) => "failed",
                Err(_) => panic!("native projection storage failed"),
            }
        };
        let projection = lab.store.current_graph_claims(&project, object).unwrap();
        let result = json!({"binding":binding,"disposition":disposition,
            "extraction":projection.as_ref().map(|p|&p.extraction),
            "publication":projection.as_ref().map(|p|&p.fingerprint)});
        wire.log(json!({"state":"source_result","result":result}));
        sources.push(result);
    }

    let (total, inputs) = lab
        .store
        .selected_graph_inputs(
            &project,
            &objects[0].0,
            &objects[1].0,
            MAX_PAIRS,
            &policy.version,
        )
        .unwrap();
    let selected = inputs.len();
    let stop = AtomicBool::new(false);
    let mut semantic = None;
    let mut proposals = BTreeMap::new();
    let mut outcomes = BTreeMap::new();
    if !inputs.is_empty() && budget.stop_reason().is_none() {
        let one = MeteredDrex { drex, wire: &wire };
        let reasoner = Reasoner {
            wire: &wire,
            descriptor: cfg.s2.clone(),
        };
        let judge = DiagnosticJudge {
            scr: Judge {
                wire: &wire,
                descriptor: cfg.verification.clone(),
                qualified: AtomicBool::new(false),
                first: Mutex::new(None),
            },
        };
        let run_id = lab
            .store
            .begin_semantic_run(
                &policy.version,
                &project,
                &inputs,
                inputs[0].coverage.clone(),
                policy,
                one.descriptor(),
                reasoner.descriptor(),
            )
            .unwrap();
        wire.log(json!({"state":"semantic_started","run_id":run_id}));
        let classified = crate::graph_v2_classification_runtime::execute(
            &lab.store, &run_id, &one, &reasoner, &stop,
        )
        .await
        .unwrap();
        for observation in &classified.observations {
            let candidate = observation.input.pair.id.clone();
            if let Some((kind, direction, evidence)) = verification::proposal(observation) {
                proposals.insert(
                    candidate.clone(),
                    json!({"kind":kind,"direction":direction,"evidence":evidence}),
                );
            }
            let outcome = if let Some(reason) = budget.stop_reason() {
                json!({"status":Status::Deferred,"reason":reason,"edge":null})
            } else {
                let result = lab
                    .store
                    .verify_relation_luna_diagnostic(&run_id, &candidate, &judge, &stop)
                    .await
                    .unwrap();
                let attempts = lab
                    .store
                    .verification_attempts(&project, &run_id, &candidate)
                    .unwrap();
                let output = json!({"status":result.status,"reason":result.reason,"edge":result.edge,
                    "attempts":attempts,"partial":result.partial});
                wire.log(json!({"state":"decision","candidate":candidate,"policy":verification::LUNA_DIAGNOSTIC_POLICY,
                    "provenance":"same_model_blind_diagnostic","admission":output}));
                output
            };
            outcomes.insert(candidate, outcome);
        }
        semantic = Some(lab.store.semantic_report(&run_id).unwrap());
    }
    // Collect claim-alone readings after graph admission. No interpretation
    // from this pass is a hint, evidence, or input to the graph writer.
    let mut interpretations = Vec::new();
    let descriptor = scr_verifier_descriptor(&cfg.verification);
    for (object, _) in &objects {
        for source in lab
            .store
            .diagnostic_claim_sources(&project, object)
            .unwrap()
        {
            let attempt = fingerprint(&(POLICY, "claim_interpretation", &source.claim.id));
            let result = if budget.stop_reason().is_some() {
                Err(Failure::Budget)
            } else {
                let body = claim_body(&descriptor, &source);
                wire.send_bounded(
                    "claim_interpretation",
                    &attempt,
                    &descriptor,
                    &body,
                    SCR_P4_INPUT_CAP,
                )
                .await
                .map_err(|e| e.reason)
                .and_then(|reply| BoundInterpretation::parse(&reply.bytes, &source))
            };
            let record = json!({"attempt":attempt,"claim_id":source.claim.id,
                "native_revision":source.snapshot.key,"extraction_publication":source.publication,
                "reading":result.as_ref().ok(),"failure":result.as_ref().err()});
            wire.log(json!({"state":"claim_interpretation","result":record}));
            interpretations.push(record);
        }
    }
    let persisted = lab
        .store
        .diagnostic_relation_groups(&project, MAX_PAIRS as u32)
        .unwrap();
    assert!(persisted.next.is_none());
    let coverage = if sources
        .iter()
        .any(|source| source["extraction"]["status"] != "complete")
    {
        "extraction_incomplete"
    } else if total == 0 {
        "no_claim_pairs"
    } else if total > selected {
        "pair_limit"
    } else {
        "all_claim_pairs_selected"
    };
    let halted = budget.stop_reason();
    let audit = classification::audit_metrics(
        semantic
            .as_ref()
            .map_or(&[], |report| report.observations.as_slice()),
    );
    atomic_json(
        &folder.join("result.json"),
        &json!({
            "schema_version":RESULT_VERSION,"case":case,"sources":sources,"pair_coverage":coverage,
            "verification_policy":verification::LUNA_DIAGNOSTIC_POLICY,
            "verification_provenance":"same_model_blind_diagnostic","trusted_ui_eligible":false,
            "claim_pair_count":total,"selected_pair_count":selected,"accounting_halt":halted,
            "semantic":semantic,"negative_audit":audit,"named_proposals_by_candidate":proposals,
            "admissions_by_candidate":outcomes,"native_relation_groups":persisted,
            "claim_interpretations":interpretations
        }),
    );
    halted.is_none()
}

fn execute(
    input: &InputFile,
    root: &Path,
    cfg: &LunaOperations,
    key: ApiKey,
    drex: &Drex,
    policy: &Policy,
) {
    let sources: BTreeMap<_, _> = input
        .objects
        .iter()
        .map(|source| (&source.source_id, source))
        .collect();
    let cases = root.join("cases");
    fs::DirBuilder::new().mode(0o700).create(&cases).unwrap();
    File::open(root).unwrap().sync_all().unwrap();
    for (index, case) in input.cases.iter().enumerate() {
        // Never interpret external IDs as path components, including on case-insensitive filesystems.
        let folder = cases.join(format!("{index:03}"));
        fs::DirBuilder::new().mode(0o700).create(&folder).unwrap();
        if !run(run_case(
            &folder,
            case,
            [sources[&case.a_source_id], sources[&case.b_source_id]],
            cfg,
            BASE,
            key.clone(),
            drex,
            policy,
        )) {
            break;
        }
    }
}

#[test]
#[ignore = "use the P6-B preparation CLI; live execution requires separate explicit approval"]
fn p6b_entrypoint() {
    let root = PathBuf::from(std::env::var_os("ARTHUR_P6B_DIRECTORY").unwrap());
    let cfg = luna_operations();
    let mode = std::env::var("ARTHUR_P6B_MODE").unwrap();
    let mut policy = routing_policy(&cfg);
    if mode == "calibrate" {
        match fs::read(root.join("policy.json")) {
            Ok(bytes) => {
                policy = serde_json::from_slice(&bytes).expect("native routing policy");
                assert!(
                    policy.valid() && policy.calibration.is_none(),
                    "provide a valid native policy without existing calibration"
                );
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("cannot read native routing policy: {error}"),
        }
        calibration::run_offline(&root, &cfg, &policy).expect("development calibration input");
        return;
    }
    let receipt = root.join("calibration.json");
    match fs::read(receipt) {
        Ok(bytes) => drex_calibration::install(
            &mut policy,
            &graph_drex::descriptor(),
            serde_json::from_slice(&bytes).expect("versioned Drex calibration"),
        )
        .expect("compatible verified-development calibration required"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("cannot read Drex calibration: {error}"),
    }
    let bytes = fs::read(root.join("input.json")).unwrap();
    let input = InputFile::parse(&bytes).expect("valid blind runner input required");
    match mode.as_str() {
        "prepare" => atomic_json(&root.join("plan.json"), &plan(&input, &cfg, &policy)),
        "run" => {
            assert!(
                policy.calibration.is_some(),
                "validated Drex calibration required before P6-B"
            );
            assert_eq!(
                std::env::var("ARTHUR_P6B_APPROVAL").as_deref(),
                Ok(RUN_TOKEN)
            );
            let freeze: Value =
                serde_json::from_slice(&fs::read(root.join("freeze.json")).unwrap()).unwrap();
            assert_eq!(
                freeze["input_sha256"],
                crate::graph_v2::benchmark::digest(&bytes)
            );
            assert_eq!(freeze["plan"], plan(&input, &cfg, &policy));
            let receipt_bytes = fs::read(root.join("calibration.json")).unwrap();
            assert_eq!(
                freeze["calibration_sha256"],
                crate::graph_v2::benchmark::digest(&receipt_bytes)
            );
            assert!(root.join("started.json").is_file());
            let key = ApiKey::parse(&std::env::var("OPENAI_API_KEY").expect("OpenAI key required"))
                .expect("invalid OpenAI key");
            let drex_key =
                ApiKey::parse(&std::env::var("DREX_API_KEY").expect("Drex key required"))
                    .expect("invalid Drex key");
            let drex = Drex::new(Arc::new(Key(drex_key))).expect("Drex transport");
            execute(&input, &root, &cfg, key, &drex, &policy);
        }
        _ => panic!("unsupported P6-B mode"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        thread,
    };

    const ASSERTION: &str = "Керамичната плочка е синя.";

    fn example() -> Value {
        json!({
            "schema_version":INPUT_VERSION,
            "objects":[
                {"source_id":"doc-a","project_id":"p","object_id":"o-a","revision_id":"r-a",
                    "title":"  Tile inventory  ","body":format!("\r\n{ASSERTION}\r\n")},
                {"source_id":"doc-b","project_id":"p","object_id":"o-b","revision_id":"r-b",
                    "title":"Отделен запис","body":ASSERTION}
            ],
            "cases":[{"case_id":"case-a","a_source_id":"doc-a","b_source_id":"doc-b"}]
        })
    }

    #[test]
    fn accepts_blind_input_and_rejects_metadata_and_invalid_bindings() {
        let example = example();
        let parse = |value: &Value| InputFile::parse(&serde_json::to_vec(value).unwrap());
        let input = parse(&example).unwrap();
        assert_eq!(input.objects[0].body, format!("\r\n{ASSERTION}\r\n"));
        let cfg = luna_operations();
        let budget = plan(&input, &cfg, &routing_policy(&cfg));
        assert_eq!(budget["max_cost_microusd"], 110_520);
        assert_eq!(budget["one_pair_per_case_bound_microusd"], 28_347);
        assert_eq!(budget["max_generation_requests"], 30);
        assert_eq!(budget["max_system_one_requests"], 4);
        assert_eq!(budget["max_paid_requests"], 34);
        assert_eq!(
            budget["native_verification_policy"],
            verification::LUNA_DIAGNOSTIC_POLICY
        );
        assert!(budget["routing_policy"]["calibration"].is_null());
        assert_eq!(
            budget["operations"]["system_one"]["descriptor"]["model"],
            graph_drex::MODEL
        );
        for name in [
            "extraction",
            "system_two",
            "independent_claim_interpretation",
            "verification_reading_and_proof",
        ] {
            assert_eq!(
                budget["operations"][name]["descriptor"]["model"],
                LUNA_MODEL
            );
        }
        let mut extra = example.clone();
        extra["cases"][0]["strata"] = json!(["secret"]);
        assert!(parse(&extra).is_err());
        extra = example.clone();
        extra["objects"][0]["claims"] = json!([]);
        assert!(parse(&extra).is_err());
        extra = example.clone();
        extra["annotations"] = json!([]);
        assert!(parse(&extra).is_err());
        extra = example.clone();
        extra["cases"][0]["b_source_id"] = json!("doc-a");
        assert!(parse(&extra).is_err());
        extra = example.clone();
        extra["objects"][1]["project_id"] = json!("other");
        assert!(parse(&extra).is_err());
        extra = example.clone();
        extra["cases"][0]["case_id"] = json!("../path");
        assert!(parse(&extra).is_err());
        extra = example.clone();
        let duplicate = extra["cases"][0].clone();
        extra["cases"].as_array_mut().unwrap().push(duplicate);
        assert!(parse(&extra).is_err());
        assert!(InputFile::parse(
            example
                .to_string()
                .replace(
                    "\"case_id\":\"case-a\"",
                    "\"case_id\":\"first\",\"case_id\":\"case-a\""
                )
                .as_bytes()
        )
        .is_err());
    }

    fn fixture_output(name: &str, request: &Value, bad_proof: bool, bad_quote: bool) -> Value {
        let payload: Value =
            serde_json::from_str(request["input"][1]["content"].as_str().unwrap()).unwrap();
        let slots = json!({"assertion":0,"additional_assertions":[]});
        let reading = json!({"link":"equivalent_commitments","scope":"applicable",
            "reference_side":null,"a":slots,"b":slots});
        match name {
            "cg2_extraction" => {
                assert!(payload["body"].as_str().unwrap().contains(ASSERTION));
                assert_eq!(payload.as_object().unwrap().len(), 2);
                let quote = if bad_quote && payload["body"] == ASSERTION {
                    "invented"
                } else {
                    ASSERTION
                };
                json!({"status":"complete","claims":[{
                    "statement":ASSERTION,"subject":"Керамичната плочка","predicate":"е синя",
                    "value":null,"polarity":"positive","modality":"fact","epistemic_status":"asserted",
                    "anchors":[{"field":"body","quote":quote}],"context":[],"context_group":null,
                    "conditions":[],"quantifiers":[],"scope":null,"time":null
                }]})
            }
            "cg2_individual_claim_interpretation" => {
                assert_eq!(payload.as_object().unwrap().len(), 1);
                assert!(payload["claim"]["source_body"]
                    .as_str()
                    .unwrap()
                    .contains(ASSERTION));
                let excerpt = |exact: &str| json!({"kind":"assertion","index":0,"exact":exact});
                json!({"form":"proposition","form_evidence":excerpt(ASSERTION),
                    "subject":excerpt("Керамичната плочка"),"predicate":excerpt("е синя"),
                    "polarity":"positive","modality":"fact","epistemic_status":"asserted",
                    "commitment":excerpt(ASSERTION),"conditions":[],"quantifiers":[],
                    "temporal_scope":[],"applicable_scope":[],"premise_context":[],"unresolved":false})
            }
            "cg2_scr_classification" => {
                let pair = &payload["pairs"][0];
                assert_eq!(pair["prior_hypothesis"]["detail"]["kind"], "contradicts");
                assert_eq!(pair["a"]["source_body"], format!("\r\n{ASSERTION}\r\n"));
                assert_eq!(pair["a"]["projection"]["anchors"][0]["start_utf8"], 2);
                json!({"answers":[{"candidate_id":pair["candidate_id"],"reading":reading}]})
            }
            "cg2_scr_blind_reading" => {
                assert!(payload.get("prior_hypothesis").is_none());
                assert!(payload.get("proposal").is_none());
                json!({"reading":reading})
            }
            "cg2_scr_evidence_review" => {
                assert!(payload.get("proposal").is_none());
                json!({"reading_applicability":"satisfied","a_modality":"fact","b_modality":"fact",
                    "subject":"same_referent","rivals":{
                        "extends":{"reason":"separate_proposition","a_evidence":0,"b_evidence":0},
                        "supports":{"reason":"no_independent_justification","a_evidence":0,"b_evidence":0}
                    },"other_competitor_unresolved":bad_proof,
                    "reviewed_a_context":[],"reviewed_b_context":[]})
            }
            _ => panic!("unexpected response schema {name}"),
        }
    }

    fn loopback(
        calls: usize,
        bad_proof: bool,
        bad_quote: bool,
        unmetered: bool,
        drex_choice: &'static str,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let mut pending_count = None;
            for _ in 0..calls {
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                std::time::Instant::now() < deadline,
                                "missing fixture request"
                            );
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => panic!("{error}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(&mut stream);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut size = None;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    assert!(!line.is_empty());
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        size = Some(value.trim().parse::<usize>().unwrap());
                    }
                }
                let mut bytes = vec![0; size.unwrap()];
                reader.read_exact(&mut bytes).unwrap();
                let mut request: Value = serde_json::from_slice(&bytes).unwrap();
                let response = if first.starts_with("POST /v1/systemone ") {
                    assert_eq!(request["model"], graph_drex::MODEL);
                    assert!(pending_count.is_none());
                    let questions = request["questions"].as_object().unwrap();
                    assert_eq!(questions.len(), 1);
                    let probabilities: BTreeMap<_, _> = questions["q0"]["criteria"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .map(|kind| (kind, if kind == drex_choice { 1.0 } else { 0.0 }))
                        .collect();
                    json!({"model":graph_drex::MODEL,"answers":{"q0":{"type":"choice",
                        "choice":drex_choice,"confidence":0.91,"probabilities":probabilities}},
                        "usage":{"input_tokens":106,"output_tokens":17}})
                } else if first.starts_with("POST /v1/responses/input_tokens ") {
                    assert_eq!(request["model"], LUNA_MODEL);
                    assert!(request.get("max_output_tokens").is_none());
                    assert_eq!(request["truncation"], "disabled");
                    assert!(pending_count.replace(request).is_none());
                    json!({"object":"response.input_tokens","input_tokens":100})
                } else {
                    assert!(first.starts_with("POST /v1/responses "));
                    let name = request["text"]["format"]["name"].as_str().unwrap();
                    let output = fixture_output(name, &request, bad_proof, bad_quote);
                    assert_eq!(request["model"], LUNA_MODEL);
                    assert_eq!(
                        request["reasoning"]["effort"],
                        if name == "cg2_scr_classification" {
                            "medium"
                        } else {
                            "none"
                        }
                    );
                    let fields = request.as_object_mut().unwrap();
                    assert_eq!(fields.remove("store"), Some(json!(false)));
                    assert_eq!(fields.remove("service_tier"), Some(json!("default")));
                    assert!(fields.remove("max_output_tokens").is_some());
                    assert_eq!(
                        fields.remove("prompt_cache_options"),
                        Some(json!({"mode":"explicit"}))
                    );
                    assert!(fields.remove("temperature").is_none());
                    assert!(
                        request == pending_count.take().unwrap(),
                        "count and generation must bind the same model, input and schema"
                    );
                    json!({"model":LUNA_MODEL,"status":"completed","service_tier":"default",
                        "usage":if unmetered { Value::Null } else {json!({"input_tokens":99,"output_tokens":20,
                            "output_tokens_details":{"reasoning_tokens":5}})},
                        "output":[{"type":"message","role":"assistant",
                            "content":[{"type":"output_text","text":output.to_string()}]}]})
                };
                let encoded = response.to_string();
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", encoded.len(), encoded).unwrap();
            }
        });
        (base, worker)
    }

    pub(super) fn offline_case(
        calls: usize,
        bad_proof: bool,
        bad_quote: bool,
        unmetered: bool,
    ) -> (bool, Value, Vec<Value>, Vec<Value>) {
        offline_case_with_policy(calls, bad_proof, bad_quote, unmetered, false, false)
    }

    fn offline_case_with_policy(
        calls: usize,
        bad_proof: bool,
        bad_quote: bool,
        unmetered: bool,
        direct: bool,
        app_namespace: bool,
    ) -> (bool, Value, Vec<Value>, Vec<Value>) {
        let cfg = luna_operations();
        let descriptor = graph_drex::descriptor();
        let mut policy = routing_policy(&cfg);
        if app_namespace {
            policy.version = classification::APP_DIAGNOSTIC_ROUTING.into();
        }
        if direct {
            use drex_calibration::{DrexCalibration, PositiveThreshold, Validation};
            let receipt =
                DrexCalibration {
                    version: drex_calibration::VERSION.into(),
                    descriptor: descriptor.key(),
                    operation: drex_calibration::binding().into(),
                    policy: drex_calibration::policy_key(&policy),
                    fit_sha256: fingerprint(&"loopback fit"),
                    validation_sha256: fingerprint(&"loopback validation"),
                    fit_review_sha256: fingerprint(&"loopback fit review"),
                    validation_review_sha256: fingerprint(&"loopback validation review"),
                    minimum_confidence: None,
                    fit_eligible: 0,
                    validation: BTreeMap::new(),
                    positives: BTreeMap::from([(
                        RelationKind::Duplicates,
                        PositiveThreshold {
                            minimum_confidence: 0.9,
                            fit_eligible: drex_calibration::MIN_FIT,
                            validation: drex_calibration::LANGUAGES
                                .into_iter()
                                .map(|lang| {
                                    (lang.into(), Validation {
                        eligible: drex_calibration::MIN_POSITIVE_VALIDATION_PER_LANGUAGE, errors: 0,
                    })
                                })
                                .collect(),
                        },
                    )]),
                };
            drex_calibration::install(&mut policy, &descriptor, receipt).unwrap();
        }
        let choice = if direct { "duplicates" } else { "contradicts" };
        let (base, worker) = loopback(calls, bad_proof, bad_quote, unmetered, choice);
        let root = tempfile::tempdir().unwrap();
        let input = InputFile::parse(example().to_string().as_bytes()).unwrap();
        let key = ApiKey::parse("fixture-no-network").unwrap();
        let drex = Drex::new(Arc::new(Key(key.clone())))
            .unwrap()
            .loopback(&format!("{base}/v1/systemone"));
        let continued = run(run_case(
            root.path(),
            &input.cases[0],
            [&input.objects[0], &input.objects[1]],
            &luna_operations(),
            &format!("{base}/v1/responses"),
            key,
            &drex,
            &policy,
        ));
        worker.join().unwrap();
        let rows = |path| {
            fs::read_to_string(root.path().join(path))
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect::<Vec<Value>>()
        };
        let result: Value =
            serde_json::from_slice(&fs::read(root.path().join("result.json")).unwrap()).unwrap();
        if result["native_relation_groups"]["groups"][0]["edges"][0]["status"] == "verified" {
            let store = CaptureStore::open(&root.path().join("graph.sqlite")).unwrap();
            let project = result["sources"][0]["binding"]["native_revision"]["project"]
                .as_str()
                .unwrap();
            let observation = &result["semantic"]["observations"][0];
            let candidate = observation["input"]["pair"]["id"].as_str().unwrap();
            let run_id = result["semantic"]["run_id"].as_str().unwrap();
            let trusted =
                run(store.verify_relation(run_id, candidate, None, &AtomicBool::new(false)))
                    .unwrap();
            assert_eq!(trusted.status, Status::Deferred);
            assert_eq!(trusted.reason, Reason::PolicyChanged);
            let page = store.claim_relation_groups(project, "", 4).unwrap();
            let edge = &page.groups[0].edges[0];
            assert_eq!(edge.status, Status::ReviewRequired);
            assert_eq!(edge.reason, Reason::PolicyChanged);
        }
        (continued, result, rows("spend.jsonl"), rows("events.jsonl"))
    }

    #[test]
    fn runs_extraction_to_verified_write_and_reconciles_wire_operations() {
        let (continued, result, spend, events) = offline_case(15, false, false, false);
        assert!(continued, "{result}");
        assert_eq!(result["sources"][0]["binding"]["revision_id"], "r-a");
        let span = &result["sources"][0]["extraction"]["claims"][0]["anchors"][0];
        assert_eq!(span["quote"], ASSERTION);
        assert_eq!(span["start_utf8"], 2);
        assert_eq!(span["end_utf8"], 2 + ASSERTION.len());
        assert_eq!(result["pair_coverage"], "all_claim_pairs_selected");
        assert_eq!(result["selected_pair_count"], 1);
        assert_eq!(result["negative_audit"]["eligible"], 0);
        let observation = &result["semantic"]["observations"][0];
        let candidate = observation["input"]["pair"]["id"].as_str().unwrap();
        assert_eq!(
            observation["one"]["judgement"]["verdict"]["detail"]["kind"],
            "contradicts"
        );
        assert!(observation["route"]["reasons"]
            .as_array()
            .unwrap()
            .contains(&json!("uncalibrated_confidence")));
        assert_eq!(
            observation["two"]["reading"]["a"]["role"],
            "equivalent_proposition"
        );
        assert_eq!(
            result["admissions_by_candidate"][candidate]["status"],
            "verified"
        );
        let reading = &result["claim_interpretations"][0];
        assert_eq!(reading["reading"]["reading"]["form"], "proposition");
        assert_eq!(reading["claim_id"], observation["input"]["pair"]["a"]);
        let edge = &result["native_relation_groups"]["groups"][0]["edges"][0];
        assert_eq!(edge["status"], "verified");
        assert_eq!(edge["policy"], verification::LUNA_DIAGNOSTIC_POLICY);
        assert_eq!(edge["verifier"]["model"], LUNA_MODEL);
        assert_eq!(result["trusted_ui_eligible"], false);
        assert_eq!(edge["kind"], "duplicates");
        assert_eq!(edge["direction"], "symmetric");
        assert_eq!(edge["evidence"].as_array().unwrap().len(), 2);
        assert_eq!(spend.len(), 16);
        assert_eq!(spend[4]["model"], graph_drex::MODEL);
        assert_eq!(spend[4]["reserved_microusd"], 7865);
        for (pair, expected) in spend.chunks_exact(2).zip([20, 20, 4, 20, 20, 20, 20, 20]) {
            assert_eq!(pair[0]["state"], "reserved");
            assert_eq!(pair[1]["state"], "reconciled");
            assert_eq!(pair[1]["estimated_microusd"], expected);
        }
        assert_eq!(
            events
                .iter()
                .filter(|e| e["state"] == "dispatch_started")
                .count(),
            15
        );
    }

    #[test]
    fn calibrated_drex_positive_skips_s2_and_requires_blinded_p4_proof() {
        for (bad_proof, expected) in [(false, "verified"), (true, "suggested")] {
            let (continued, result, spend, _) =
                offline_case_with_policy(13, bad_proof, false, false, true, false);
            assert!(continued, "{result}");
            let observation = &result["semantic"]["observations"][0];
            assert!(observation["two"].is_null());
            assert_eq!(observation["route"]["reasons"], json!([]));
            assert_eq!(observation["effective"]["judgement"]["evidence"], json!([]));
            assert_eq!(
                observation["one"]["drex_scores"]["probabilities"]["duplicates"],
                1.0
            );
            assert_eq!(observation["one"]["drex_scores"]["margin"], 1.0);
            let edge = &result["native_relation_groups"]["groups"][0]["edges"][0];
            assert_eq!(edge["status"], expected);
            assert_eq!(
                edge["evidence"].as_array().unwrap().len(),
                if bad_proof { 0 } else { 2 }
            );
            assert_eq!(spend.len(), 14);
        }
    }

    #[test]
    fn graph_application_same_model_diagnostic_keeps_grounded_suggestion() {
        let (continued, result, _, _) =
            offline_case_with_policy(15, false, false, false, false, true);
        assert!(continued, "{result}");
        let observation = &result["semantic"]["observations"][0];
        assert_eq!(
            observation["input"]["policy_version"],
            classification::APP_DIAGNOSTIC_ROUTING
        );
        assert_eq!(observation["two"]["judgement"]["model"], LUNA_MODEL);
        let edge = &result["native_relation_groups"]["groups"][0]["edges"][0];
        assert_eq!(edge["policy"], verification::LUNA_DIAGNOSTIC_POLICY);
        assert_eq!(edge["status"], "suggested");
        assert_eq!(edge["verifier"]["model"], LUNA_MODEL);
        assert_eq!(edge["evidence"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn holds_unresolved_proof_and_invalid_extraction() {
        let (_, result, _, _) = offline_case(15, true, false, false);
        let edge = &result["native_relation_groups"]["groups"][0]["edges"][0];
        assert_eq!(edge["status"], "suggested");
        let (_, result, spend, _) = offline_case(6, false, true, false);
        assert_eq!(result["pair_coverage"], "extraction_incomplete");
        assert_eq!(result["sources"][1]["extraction"]["status"], "failed");
        assert_eq!(result["semantic"], Value::Null);
        assert_eq!(spend.len(), 6);
    }

    #[test]
    fn counted_responses_rejects_model_substitution_before_transport() {
        let root = tempfile::tempdir().unwrap();
        let budget = Budget::with_ceiling(root.path(), 100_000);
        let wire = Responses {
            base: "http://127.0.0.1:1",
            retain_replies: true,
            client: client(),
            key: ApiKey::parse("fixture-no-network").unwrap(),
            budget: &budget,
            diagnostics: Mutex::new(journal(&root.path().join("events.jsonl"))),
        };
        let mut desc = luna_operations().extraction;
        assert_eq!(
            run(wire.send("extraction", "attempt", &desc, &json!({"model":"gpt-4.1"})))
                .err()
                .unwrap()
                .reason,
            Failure::ModelMismatch
        );
        desc.revision = Some("gpt-5.4-mini".into());
        assert_eq!(
            run(wire.send("extraction", "attempt", &desc, &json!({"model":LUNA_MODEL})))
                .err()
                .unwrap()
                .reason,
            Failure::ModelMismatch
        );
        assert_eq!(
            fs::metadata(root.path().join("spend.jsonl")).unwrap().len(),
            0
        );
        assert_eq!(
            fs::metadata(root.path().join("events.jsonl"))
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn unmetered_dispatch_keeps_the_full_reservation_and_stops() {
        let (continued, result, spend, _) = offline_case(2, false, false, true);
        assert!(!continued);
        assert_eq!(result["accounting_halt"], "uncertain");
        assert_eq!(
            result["sources"][1]["disposition"],
            "skipped_after_accounting_halt"
        );
        assert_eq!(spend.len(), 2);
        assert_eq!(spend[1]["held_microusd"], spend[0]["reserved_microusd"]);
    }
}
