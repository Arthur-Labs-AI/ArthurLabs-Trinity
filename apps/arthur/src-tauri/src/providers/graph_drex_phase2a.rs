//! Development-only raw Drex collection. The production fitter is separate.
use super::*;
use crate::graph_v2::{
    claims::{
        ClaimId, EpistemicStatus, Modality, ObjectId, Polarity, ProjectId, RevisionId, RevisionKey,
    },
    classification::{ClaimSource, Coverage, Request},
    decision::Pair,
    drex_calibration,
    retrieval::Channel,
};

const CORPUS: &str =
    include_str!("../../../../../docs/architecture/cognitive-graph-v2/quality/drex-phase2a.tsv");
const POLICY: &str = "cg2.drex-development.1";

fn literal_source(id: &str, side: &str, text: &str, slot: usize) -> ClaimSource {
    let lines: Vec<_> = text.split(" ¶ ").collect();
    let statement = lines[slot];
    let start = lines[..slot]
        .iter()
        .map(|line| line.len() + 1)
        .sum::<usize>();
    let wire_id = fingerprint(&(POLICY, id, side));
    let snapshot = Snapshot {
        key: RevisionKey {
            project: ProjectId("phase2a-synthetic".into()),
            object: ObjectId(wire_id.clone()),
            revision: RevisionId(format!("{wire_id}-r1")),
        },
        title: format!("Source {side}"),
        body: lines.join("\n"),
    };
    let claim = Claim {
        id: ClaimId(format!("{wire_id}-{slot}")),
        statement: statement.into(),
        subject: "Unannotated source assertion".into(),
        predicate: statement.into(),
        value: None,
        polarity: Polarity::Positive,
        modality: Modality::Assertion,
        epistemic_status: EpistemicStatus::Asserted,
        anchors: vec![Span {
            field: Field::Body,
            start_utf8: start,
            end_utf8: start + statement.len(),
            quote: statement.into(),
        }],
        context: vec![],
        context_group: None,
        conditions: vec![],
        quantifiers: vec![],
        scope: None,
        time: None,
    };
    let extraction = Extraction {
        version: CLAIMS_VERSION.into(),
        key: snapshot.key.clone(),
        status: ExtractionStatus::Complete,
        claims: vec![claim.clone()],
    };
    ClaimSource {
        snapshot,
        publication: fingerprint(&extraction),
        extraction,
        claim,
        generation: 0,
    }
}

fn requests(include_robustness: bool) -> Vec<Request> {
    requests_from(CORPUS, include_robustness)
}

fn requests_from(corpus: &str, include_robustness: bool) -> Vec<Request> {
    let mut seen = BTreeSet::new();
    let mut requests: Vec<_> = corpus
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            let [id, _, language, _, _, _, a_slot, b_slot, a, b, _, _, _] = fields.as_slice()
            else {
                panic!("invalid Phase 2A row");
            };
            assert!(seen.insert(*id) && matches!(*language, "bg" | "en" | "mixed"));
            if *language == "mixed" && !include_robustness {
                return None;
            }
            let a = literal_source(id, "A", a, a_slot.parse().unwrap());
            let b = literal_source(id, "B", b, b_slot.parse().unwrap());
            let input = Input {
                pair: Pair {
                    id: (*id).into(),
                    a: a.claim.id.clone(),
                    b: b.claim.id.clone(),
                    a_revision: a.snapshot.key.revision.clone(),
                    b_revision: b.snapshot.key.revision.clone(),
                },
                a,
                b,
                channels: BTreeMap::from([(Channel::Exhaustive, 1)]),
                coverage: Coverage {
                    partial_budget: false,
                    partial_claims: false,
                    missing_vectors: 0,
                    graph_truncated: false,
                    object_only_pairs: 0,
                },
                ontology_version: ONTOLOGY_VERSION.into(),
                pipeline_version: classification::PIPELINE.into(),
                policy_version: POLICY.into(),
                project_epoch: POLICY.into(),
            };
            Some(Request {
                id: (*id).into(),
                stage: Stage::One,
                inputs: vec![input],
                prior: vec![None],
                reasons: vec![vec![]],
            })
        })
        .collect();
    // Preset interleaving prevents early stops from yielding a language block.
    requests.sort_by_key(|request| fingerprint(&("phase2a-order.1", &request.id)));
    requests
}

#[cfg(test)]
fn plan(requests: &[Request]) -> Value {
    plan_for(requests, CORPUS)
}

fn plan_for(requests: &[Request], corpus: &str) -> Value {
    let descriptor = graph_drex::descriptor();
    let reserve = descriptor
        .reserve(graph_drex::INPUT_TOKEN_LIMIT as usize)
        .unwrap();
    let wires: Vec<_> = requests
        .iter()
        .map(|request| {
            (
                request.id.as_str(),
                fingerprint(&graph_drex::body(request, &descriptor).unwrap()),
            )
        })
        .collect();
    let limit = reserve * requests.len() as u64;
    assert!(limit <= 1_000_000);
    let plan = json!({
        "scope": POLICY, "endpoint": graph_drex::ENDPOINT, "descriptor": descriptor,
        "drex_operation": drex_calibration::binding(), "corpus_sha256": crate::graph_v2::benchmark::digest(corpus.as_bytes()),
        "requests": wires, "max_requests": requests.len(), "max_microusd": limit,
    });
    json!({"approval_digest": fingerprint(&plan), "plan": plan})
}

async fn collect(
    requests: &[Request],
    provider: &dyn Provider,
    budget: &Budget,
    journal: &mut Journal,
) {
    for request in requests {
        budget.scope(&request.id, None);
        let start = std::time::Instant::now();
        let result = budget
            .request(
                "system_one",
                &request.id,
                provider.descriptor(),
                provider.classify(request),
            )
            .await;
        let ms = start.elapsed().as_millis();
        match result {
            Ok(reply) => {
                let outcomes =
                    classification::parse(&reply.bytes, &request.inputs, provider.descriptor())
                        .expect("Drex adapter emits a native answer envelope");
                let semantic = outcomes[&request.id]
                    .as_ref()
                    .expect("validated native answer");
                journal.append(json!({"id":request.id,"latency_ms":ms,"reported_model":reply.reported_model,
                    "input_tokens":reply.input_tokens,"output_tokens":reply.output_tokens,
                    "estimated_microusd":reply.input_tokens.zip(reply.output_tokens).map(|(i,o)| estimated_cost(provider.descriptor(),i,o)),
                    "semantic":semantic}));
            }
            Err(error) => {
                journal.append(
                    json!({"id":request.id,"latency_ms":ms,"failure":error.reason,
                    "input_tokens":error.input_tokens,"output_tokens":error.output_tokens}),
                );
                break;
            }
        }
    }
}

fn replay_routing(requests: &[Request], plan: &Value, path: &Path) -> Value {
    let journal = fs::read_to_string(path).expect("read frozen diagnostic journal");
    let mut lines = journal.lines();
    let recorded: Value = serde_json::from_str(lines.next().expect("journal header")).unwrap();
    assert_eq!(&recorded, plan);
    let by_id: BTreeMap<_, _> = requests
        .iter()
        .map(|r| (r.id.as_str(), &r.inputs[0]))
        .collect();
    let policy = policy(Arm::D, None, false);
    let descriptor = graph_drex::descriptor();
    let rows: Vec<_> = lines
        .filter_map(|line| {
            let entry: Value = serde_json::from_str(line).unwrap();
            let raw = entry.get("semantic")?;
            assert_eq!(entry["reported_model"], descriptor.model);
            let id = entry["id"].as_str().unwrap();
            let answer: classification::Semantic = serde_json::from_value(raw.clone()).unwrap();
            let route = classification::route(POLICY, by_id[id], &answer, &descriptor, &policy);
            let audit_ppm = policy
                .audit_ppm
                .get(&route.stratum)
                .unwrap_or(&policy.audit_ppm["routine"]);
            Some(json!({"id":id, "route":route, "negative_audit_ppm":audit_ppm}))
        })
        .collect();
    json!({"approval_digest":plan["approval_digest"], "rows":rows})
}

#[test]
#[ignore = "Phase 2A offline plan or explicitly authorized standing-ledger Drex collection"]
fn drex_phase2a_entrypoint() {
    let corpus = std::env::var_os("ARTHUR_DREX_EXPERIMENT_CORPUS")
        .map(|path| fs::read_to_string(path).expect("read frozen development corpus"));
    let corpus = corpus.as_deref().unwrap_or(CORPUS);
    let mut requests = requests_from(
        corpus,
        std::env::var("ARTHUR_DREX_PHASE2A_MIXED").as_deref() == Ok("include"),
    );
    if let Some(path) = std::env::var_os("ARTHUR_DREX_EXPERIMENT_P1") {
        let mut inputs: BTreeMap<String, Input> =
            serde_json::from_slice(&fs::read(path).expect("read frozen P1 observations"))
                .expect("valid native P1 inputs");
        assert_eq!(inputs.len(), requests.len());
        for request in &mut requests {
            let mut input = inputs
                .remove(&request.id)
                .expect("matching frozen P1 input");
            assert_eq!(input.pair.id, request.id);
            // Hand-authored diagnostic projections leave publication generation to native Rust.
            for source in [&mut input.a, &mut input.b] {
                if source.publication.is_empty() {
                    source.publication = fingerprint(&source.extraction);
                }
            }
            for (saved, enrolled) in [
                (&input.a, &request.inputs[0].a),
                (&input.b, &request.inputs[0].b),
            ] {
                assert_eq!(saved.snapshot.body, enrolled.snapshot.body);
            }
            input.validate().unwrap();
            request.inputs[0] = input;
        }
    }
    let plan = plan_for(&requests, corpus);
    let mode = std::env::var("ARTHUR_DREX_PHASE2A_MODE").unwrap_or_else(|_| "plan".into());
    if mode == "plan" || mode == "replay" {
        let report = if mode == "replay" {
            let journal = PathBuf::from(
                std::env::var_os("ARTHUR_DREX_PHASE2A_JOURNAL").expect("frozen predictions file"),
            );
            replay_routing(&requests, &plan, &journal)
        } else {
            plan
        };
        let output =
            PathBuf::from(std::env::var_os("ARTHUR_DREX_PHASE2A_PLAN").expect("fresh plan file"));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(output)
            .expect("write offline plan");
        serde_json::to_writer_pretty(&mut file, &report).unwrap();
        file.sync_all().unwrap();
        return;
    }
    assert_eq!(mode, "run");
    let digest = plan["approval_digest"].as_str().unwrap();
    assert_eq!(
        std::env::var("ARTHUR_DREX_PHASE2A_APPROVED_DIGEST").as_deref(),
        Ok(digest),
        "explicit approval of this exact corpus, provider payload and budget required"
    );
    let key = ApiKey::parse(&std::env::var("DREX_API_KEY").expect("Drex credential required"))
        .expect("invalid Drex credential");
    let root =
        PathBuf::from(std::env::var_os("ARTHUR_DREX_PHASE2A_OUTPUT").expect("fresh output path"));
    new_run_directory(APPROVAL, &root).expect("fresh private directory required");
    let mut journal = Journal(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(root.join("predictions.jsonl"))
            .unwrap(),
    );
    journal.append(plan.clone());
    let ceiling = plan["plan"]["max_microusd"].as_u64().unwrap();
    let budget = Budget::standing(
        &root,
        &format!("phase2a-{digest}"),
        digest,
        ceiling,
        ceiling,
    )
    .expect("standing ledger must admit the complete reservation schedule");
    let provider = Drex::new(Arc::new(Key(key))).unwrap();
    run(collect(&requests, &provider, &budget, &mut journal));
}

#[test]
fn drex_phase2a_frozen_plan_is_label_blind_and_under_one_dollar() {
    let primary = requests(false);
    assert_eq!(primary.len(), 98);
    let full = requests(true);
    assert_eq!(full.len(), 116);
    assert_eq!(plan(&primary)["plan"]["max_microusd"], 770_770);
    assert_eq!(plan(&full)["plan"]["max_microusd"], 912_340);
    let descriptor = graph_drex::descriptor();
    for request in full {
        let input = &request.inputs[0];
        let wire = graph_drex::body(&request, &descriptor).unwrap();
        assert_eq!(
            wire["state"]["q0"]["A"]["projection"]["statement"],
            input.a.claim.statement
        );
        assert_eq!(
            wire["state"]["q0"]["B"]["projection"]["statement"],
            input.b.claim.statement
        );
        assert_eq!(wire["state"]["q0"].as_object().unwrap().len(), 2);
        for side in ["A", "B"] {
            assert_eq!(wire["state"]["q0"][side].as_object().unwrap().len(), 4);
        }
    }
}

#[test]
fn phase2a_collector_records_loopback_scores_and_settles_usage() {
    let descriptor = graph_drex::descriptor();
    let requests = requests(false);
    let request = &requests[0];
    let wire = graph_drex::body(request, &descriptor).unwrap();
    let probabilities = wire["questions"]["q0"]["criteria"]
        .as_object()
        .unwrap()
        .keys()
        .map(|key| (key.clone(), if key == "no_relation" { 1.0 } else { 0.0 }))
        .collect::<BTreeMap<_, _>>();
    let response = json!({"model":descriptor.model,"answers":{"q0":{"type":"choice",
        "choice":"no_relation","confidence":0.93,"probabilities":probabilities}},
        "usage":{"input_tokens":200,"output_tokens":4}});
    let (endpoint, seen) =
        crate::test_support::serve_once("/v1/systemone", "200 OK", response.to_string());
    let provider = Drex::new(Arc::new(Key(ApiKey::parse("fixture-no-network").unwrap())))
        .unwrap()
        .loopback(&endpoint);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("predictions.jsonl");
    let mut journal = Journal(File::create(&path).unwrap());
    let budget = Budget::with_ceiling(folder.path(), 10_000);
    run(collect(
        std::slice::from_ref(request),
        &provider,
        &budget,
        &mut journal,
    ));
    assert!(!seen.recv().unwrap().is_empty());
    let decision: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(decision["semantic"]["drex_scores"]["choice"], "no_relation");
    assert_eq!(
        decision["semantic"]["judgement"]["confidence"]["self_reported"],
        0.93
    );
    assert_eq!(decision["input_tokens"], 200);
    assert_eq!(decision["estimated_microusd"], 6);
    assert_eq!(budget.remaining(), 9_994);
}
