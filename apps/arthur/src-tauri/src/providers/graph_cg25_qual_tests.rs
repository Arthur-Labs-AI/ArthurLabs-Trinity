//! CGv2.5 final qualification: Drex classification batch probe
//! (owner-authorized only; dispatches paid Drex requests).
//!
//! The same frozen, representative claim pairs are classified at several
//! batch sizes through the production Drex adapter and its 110 RPM pacing.
//! Batch 3 is run twice as a repeatability control. Reported per size:
//! latency, decisions/s, completeness, identity mapping, label consistency
//! against the first batch-3 run, evidence-anchor validity, and
//! malformed/truncated responses.
use crate::graph_v2::app_usage::StepUsage;
use crate::graph_v2::classification::{parse, Input, Provider, Request, Stage};
use crate::graph_v2::decision::Verdict;
use crate::graph_v2::ontology::Label;
use crate::providers::ai::AiService;
use crate::providers::ai_config::AiConfigStore;
use crate::providers::graph_app::Providers;
use crate::providers::secrets::FileSecretStore;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn label(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Classified(Label::Relation { kind, direction }) => {
            format!("{kind:?}/{direction:?}")
        }
        Verdict::Classified(Label::NoRelation { .. }) => "no_relation".into(),
        Verdict::Abstain => "abstain".into(),
        Verdict::Failed(f) => format!("failed:{f:?}"),
    }
}

#[test]
#[ignore = "owner-authorized CGv2.5 qualification; dispatches paid Drex requests"]
fn cg25_drex_batch_probe() {
    assert_eq!(
        std::env::var("ARTHUR_CG25_QUAL_APPROVED").as_deref(),
        Ok("YES")
    );
    let root = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_CG25_QUAL_ROOT").expect("qualification profile"),
    );
    assert!(root.is_absolute() && root.join("credentials").is_dir());
    let out =
        std::path::PathBuf::from(std::env::var_os("ARTHUR_CG25_QUAL_OUT").expect("output path"));
    let raw: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("ARTHUR_CG25_QUAL_INPUTS").expect("inputs")).unwrap(),
    )
    .unwrap();
    let records = raw.as_array().unwrap().clone();
    let inputs: Vec<Input> = records
        .iter()
        .map(|r| serde_json::from_value(r["payload"]["input"].clone()).unwrap())
        .collect();
    let sizes: Vec<usize> = std::env::var("ARTHUR_CG25_QUAL_SIZES")
        .unwrap_or("3,3,6,8".into())
        .split(',')
        .map(|v| v.trim().parse().unwrap())
        .collect();
    let max_bytes: usize = std::env::var("ARTHUR_CG25_QUAL_MAX_BYTES")
        .unwrap_or("65536".into())
        .parse()
        .unwrap();

    let ai = AiService::new(
        AiConfigStore::new(root.join("ai/config.json")),
        Arc::new(FileSecretStore::new(root.join("credentials"))),
        None,
    );
    let usage = Arc::new(StepUsage::new(u64::MAX / 4, u32::MAX));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let run_id = uuid::Uuid::new_v4().to_string();
    let mut reference: Option<BTreeMap<String, String>> = None;
    let mut levels = Vec::new();
    let mut samples = Vec::new();
    for (round, &size) in sizes.iter().enumerate() {
        // A fresh adapter per round: same pacing, no shared rate state.
        let providers = Providers::new(&ai, &usage, "opencode").expect("configured providers");
        let drex = providers.one.with_batch_limits(size, max_bytes);
        let descriptor = drex.descriptor().clone();
        // Rotate order per round so position in a batch is not confounded.
        let mut order: Vec<usize> = (0..inputs.len()).collect();
        order.rotate_left((round * 5) % inputs.len());
        let chunks: Vec<Vec<usize>> = order.chunks(size).map(|c| c.to_vec()).collect();
        let started = Instant::now();
        let results = runtime.block_on(async {
            let semaphore = Arc::new(tokio::sync::Semaphore::new(3));
            let mut set = crate::graph_v2_concurrency::TaskSet::default();
            for (index, chunk) in chunks.iter().enumerate() {
                let semaphore = semaphore.clone();
                let request = Request {
                    id: crate::graph_v2::classification::fingerprint(&(&run_id, round, index)),
                    stage: Stage::One,
                    inputs: chunk.iter().map(|&i| inputs[i].clone()).collect(),
                    prior: vec![None; chunk.len()],
                    reasons: vec![vec![]; chunk.len()],
                };
                let drex = &drex;
                set.push(async move {
                    let _permit = semaphore.acquire_owned().await.unwrap();
                    let t0 = started.elapsed();
                    let body_ok =
                        crate::providers::graph_drex::body(&request, drex.descriptor()).is_ok();
                    let reply =
                        tokio::time::timeout(Duration::from_secs(90), drex.classify(&request))
                            .await;
                    (index, request, body_ok, t0, started.elapsed(), reply)
                });
            }
            let mut done = Vec::new();
            while let Some(item) = set.next().await {
                done.push(item);
            }
            done
        });
        let wall = started.elapsed().as_secs_f64();
        let mut labels = BTreeMap::new();
        let (mut complete, mut malformed, mut failed, mut decisions, mut anchors_bad) =
            (0, 0, 0, 0usize, 0usize);
        let mut latencies = Vec::new();
        for (index, request, body_ok, t0, t1, reply) in results {
            latencies.push((t1 - t0).as_secs_f64());
            let outcome = match reply {
                Err(_) => {
                    failed += 1;
                    "timeout".to_string()
                }
                Ok(Err(e)) => {
                    failed += 1;
                    format!(
                        "{:?}{}",
                        e.reason,
                        if body_ok {
                            ""
                        } else {
                            " (request over byte cap)"
                        }
                    )
                }
                Ok(Ok(completion)) => {
                    match parse(&completion.bytes, &request.inputs, &descriptor) {
                        Err(e) => {
                            malformed += 1;
                            format!("malformed:{e:?}")
                        }
                        Ok(answers) => {
                            let mut ok_here = 0;
                            for input in &request.inputs {
                                match answers.get(&input.pair.id) {
                                    Some(Ok(semantic)) => {
                                        ok_here += 1;
                                        labels.insert(
                                            input.pair.id.clone(),
                                            label(&semantic.judgement.verdict),
                                        );
                                    }
                                    Some(Err(_)) => anchors_bad += 1,
                                    None => {}
                                }
                            }
                            decisions += ok_here;
                            if ok_here == request.inputs.len() {
                                complete += 1
                            }
                            format!("ok:{ok_here}/{}", request.inputs.len())
                        }
                    }
                }
            };
            samples.push(serde_json::json!({"round": round, "size": size, "index": index,
                "pairs": request.inputs.len(), "latency_s": (t1 - t0).as_secs_f64(), "outcome": outcome}));
        }
        latencies.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p = |q: f64| {
            latencies[((q * latencies.len() as f64).ceil() as usize).clamp(1, latencies.len()) - 1]
        };
        let agreement = reference.as_ref().map(|r| {
            let shared: Vec<_> = r.keys().filter(|k| labels.contains_key(*k)).collect();
            let same = shared.iter().filter(|k| r[**k] == labels[**k]).count();
            serde_json::json!({"compared": shared.len(), "same_label": same})
        });
        let entry = serde_json::json!({
            "round": round, "batch_size": size, "requests": chunks.len(), "pairs": inputs.len(),
            "complete_requests": complete, "malformed": malformed, "failed": failed,
            "decisions": decisions, "invalid_answers": anchors_bad, "missing": inputs.len() - decisions - anchors_bad,
            "wall_s": wall, "decisions_per_s": decisions as f64 / wall,
            "latency_p50_s": p(0.5), "latency_max_s": p(1.0),
            "agreement_with_first_batch3": agreement, "drex_429_retries": drex.rate_limited.load(std::sync::atomic::Ordering::Relaxed),
        });
        println!("CG25_DREX_BATCH {entry}");
        if reference.is_none() && size == 3 {
            reference = Some(labels.clone());
        }
        levels.push((entry, labels));
    }
    let (reported, unresolved) = usage.take();
    let per_pair: BTreeMap<String, serde_json::Value> = records.iter().zip(&inputs).map(|(r, i)| {
        (i.pair.id.clone(), serde_json::json!({"meta": r["meta"],
            "labels": levels.iter().map(|(e, l)| serde_json::json!({"round": e["round"], "size": e["batch_size"], "label": l.get(&i.pair.id)})).collect::<Vec<_>>()}))
    }).collect();
    let report = serde_json::json!({"run_id": run_id, "max_input_bytes": max_bytes,
        "levels": levels.iter().map(|(e, _)| e).collect::<Vec<_>>(), "per_pair": per_pair, "samples": samples,
        "meter": {"reported_microusd": reported, "unresolved_microusd": unresolved}});
    std::fs::write(&out, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!("CG25_DREX_BATCH_DONE reported_microusd={reported} unresolved={unresolved}");
}

// ---------------------------------------------------------------------------
// CGv2.5 semantic remediation campaign (owner-authorized; paid requests).
// ---------------------------------------------------------------------------
use crate::graph_v2::claims::{ClaimId, ObjectId, ProjectId, RevisionId, RevisionKey, Snapshot};
use crate::graph_v2::reasoner::{self as rsn, Contract, Reasoner};

fn campaign_idea(
    id: &str,
    value: &serde_json::Value,
) -> (rsn::Idea, crate::graph_v2::claims::Extraction) {
    let snapshot = Snapshot {
        key: RevisionKey {
            project: ProjectId("cg25-campaign".into()),
            object: ObjectId(id.into()),
            revision: RevisionId(
                value
                    .get("revision")
                    .and_then(|v| v.as_str())
                    .unwrap_or("r1")
                    .into(),
            ),
        },
        title: value["title"].as_str().unwrap().into(),
        body: value["body"].as_str().unwrap().into(),
    };
    let mut extraction = crate::graph_v2::segments::segment(&snapshot);
    // Claim ids unique per side (the classifier rejects identical endpoints).
    for claim in &mut extraction.claims {
        claim.id = ClaimId(format!("{id}:{}", claim.id.0));
    }
    let segments = extraction
        .claims
        .iter()
        .filter_map(|c| c.anchors.first())
        .filter(|a| a.field == crate::graph_v2::claims::Field::Body)
        .map(|a| (a.start_utf8, a.end_utf8))
        .collect();
    (rsn::Idea::from_snapshot(&snapshot, segments), extraction)
}

struct Job {
    label: String,
    phase: &'static str,
    contract: Contract,
    batch: usize,
    cases: Vec<String>,
    request: rsn::Request,
}

/// Owner-gated. Predeclared volume is enforced: ARTHUR_CG25_SEM_EXPECTED must
/// equal the number of reasoner requests this configuration builds.
#[test]
#[ignore = "owner-authorized CGv2.5 semantic remediation campaign; dispatches paid requests"]
fn cg25_reasoner_semantic_campaign() {
    assert_eq!(
        std::env::var("ARTHUR_CG25_QUAL_APPROVED").as_deref(),
        Ok("YES")
    );
    let root = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_CG25_QUAL_ROOT").expect("profile with credentials"),
    );
    let out_dir =
        std::path::PathBuf::from(std::env::var_os("ARTHUR_CG25_SEM_OUT").expect("output dir"));
    let cases: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("ARTHUR_CG25_SEM_CASES").expect("cases")).unwrap(),
    )
    .unwrap();
    let groups: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("ARTHUR_CG25_SEM_GROUPS").expect("groups")).unwrap(),
    )
    .unwrap();
    let dry = std::env::var("ARTHUR_CG25_SEM_DRY").as_deref() == Ok("1");
    let contracts = [Contract::V1, Contract::V2];
    let mut jobs: Vec<Job> = Vec::new();
    let mut extractions = std::collections::BTreeMap::new();
    let mut ideas = std::collections::BTreeMap::new();
    for case in cases["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let (f, fe) = campaign_idea(&format!("{id}#F"), &case["focus"]);
        let (p, pe) = campaign_idea(&format!("{id}#P"), &case["partner"]);
        extractions.insert(f.object.clone(), fe);
        extractions.insert(p.object.clone(), pe);
        ideas.insert(f.object.clone(), f.clone());
        ideas.insert(p.object.clone(), p.clone());
        for contract in contracts {
            let repeats = if case["group"] == "context" { 2 } else { 1 };
            for rep in 0..repeats {
                jobs.push(Job {
                    label: format!("{id}|{:?}|single|rep{rep}", contract),
                    phase: if rep == 0 { "primary" } else { "stability" },
                    contract,
                    batch: 1,
                    cases: vec![id.into()],
                    request: rsn::Request {
                        id: String::new(),
                        focus: f.clone(),
                        partners: vec![rsn::Partner {
                            idea: p.clone(),
                            hints: vec![],
                            retry_feedback: Vec::new(),
                        }],
                    },
                });
            }
        }
    }
    for group in groups["groups"].as_array().unwrap() {
        let gid = group["id"].as_str().unwrap();
        let (f, _) = campaign_idea(&format!("{gid}#F"), &group["focus"]);
        let partners: Vec<rsn::Partner> = group["partners"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, v)| rsn::Partner {
                idea: campaign_idea(&format!("{gid}#P{i}"), v).0,
                hints: vec![],
                retry_feedback: Vec::new(),
            })
            .collect();
        for contract in contracts {
            for batch in [4usize, 2, 1] {
                for (n, chunk) in partners.chunks(batch).enumerate() {
                    jobs.push(Job {
                        label: format!("{gid}|{:?}|batch{batch}|{n}", contract),
                        phase: "batching",
                        contract,
                        batch,
                        cases: chunk.iter().map(|p| p.idea.object.clone()).collect(),
                        request: rsn::Request {
                            id: String::new(),
                            focus: f.clone(),
                            partners: chunk.to_vec(),
                        },
                    });
                }
            }
        }
    }
    let run_id = uuid::Uuid::new_v4().to_string();
    for (i, job) in jobs.iter_mut().enumerate() {
        job.request.id = crate::graph_v2::classification::fingerprint(&("cg25-sem", &run_id, i));
        job.request
            .validate()
            .unwrap_or_else(|e| panic!("{}: {e:?}", job.label));
    }
    let by_phase = jobs.iter().fold(
        std::collections::BTreeMap::<&str, usize>::new(),
        |mut m, j| {
            *m.entry(j.phase).or_default() += 1;
            m
        },
    );
    println!(
        "CG25_SEM_PLAN reasoner_requests={} by_phase={by_phase:?}",
        jobs.len()
    );
    let expected: usize = std::env::var("ARTHUR_CG25_SEM_EXPECTED")
        .expect("predeclared request count")
        .parse()
        .unwrap();
    assert_eq!(
        jobs.len(),
        expected,
        "configuration differs from the predeclared request count"
    );
    std::fs::create_dir_all(&out_dir).unwrap();
    std::fs::write(out_dir.join("prompts.json"), serde_json::to_vec_pretty(&serde_json::json!({
        "v1": {"sha256": crate::graph_v2::embedding::digest(rsn::system_prompt(Contract::V1).as_bytes()), "schema": Contract::V1.schema()},
        "v2": {"sha256": crate::graph_v2::embedding::digest(rsn::system_prompt(Contract::V2).as_bytes()), "schema": Contract::V2.schema(),
               "prompt": rsn::system_prompt(Contract::V2)},
    })).unwrap()).unwrap();
    if dry {
        return;
    }
    let ai = AiService::new(
        AiConfigStore::new(root.join("ai/config.json")),
        Arc::new(FileSecretStore::new(root.join("credentials"))),
        None,
    );
    let usage = Arc::new(StepUsage::new(u64::MAX / 4, u32::MAX));
    let providers = Providers::new(&ai, &usage, "opencode")
        .expect("configured providers")
        .with_audit(&root, "cg25-semantic-campaign")
        .unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let started = Instant::now();
    let results: Vec<serde_json::Value> = runtime.block_on(async {
        let semaphore = Arc::new(tokio::sync::Semaphore::new(8));
        let mut set = crate::graph_v2_concurrency::TaskSet::default();
        for job in &jobs {
            let semaphore = semaphore.clone();
            let reasoner: &dyn Reasoner = if job.contract == Contract::V2 { &*providers.reasoner_v2 } else { &*providers.reasoner };
            set.push(async move {
                let _permit = semaphore.acquire_owned().await.unwrap();
                let t0 = started.elapsed();
                let reply = tokio::time::timeout(Duration::from_secs(120), reasoner.reason(&job.request)).await;
                let latency = (started.elapsed() - t0).as_secs_f64();
                let (state, raw, tokens, outcome) = match reply {
                    Err(_) => ("timeout".to_string(), None, (None, None), None),
                    Ok(Err(e)) => (format!("{:?}", e.reason), None, (e.input_tokens, e.output_tokens), None),
                    Ok(Ok(c)) => {
                        let raw: Option<serde_json::Value> = serde_json::from_slice(&c.bytes).ok();
                        let outcome = rsn::decode(&c.bytes).map_err(|e| format!("{e:?}"))
                            .and_then(|w| rsn::validate_with(job.contract, &job.request, &w).map_err(|e| format!("{e:?}")));
                        ("ok".to_string(), raw, (c.input_tokens, c.output_tokens), Some(outcome))
                    }
                };
                serde_json::json!({"label": job.label, "phase": job.phase, "contract": job.contract, "batch": job.batch,
                    "cases": job.cases, "request_id": job.request.id, "partners": job.request.partners.iter().map(|p| &p.idea.object).collect::<Vec<_>>(),
                    "state": state, "latency_s": latency, "input_tokens": tokens.0, "output_tokens": tokens.1,
                    "raw": raw, "outcome": outcome.as_ref().and_then(|o| o.as_ref().ok()),
                    "validation_error": outcome.as_ref().and_then(|o| o.as_ref().err())})
            });
        }
        let mut done = Vec::new();
        while let Some(r) = set.next().await {
            done.push(r);
        }
        done
    });
    let mut file = std::fs::File::create(out_dir.join("reasoner-results.jsonl")).unwrap();
    for r in &results {
        use std::io::Write;
        writeln!(file, "{}", r).unwrap();
    }
    println!(
        "CG25_SEM_REASONER done={} wall_s={:.1}",
        results.len(),
        started.elapsed().as_secs_f64()
    );

    // Targeted blind Drex on v2 primary proposals' first cited segment pair.
    // The reasoner's label is not supplied; one classification per relation.
    let mut drex_inputs: Vec<(String, Input)> = Vec::new();
    for r in results
        .iter()
        .filter(|r| r["phase"] == "primary" && r["contract"] == "v2")
    {
        for p in r["outcome"]["proposals"].as_array().into_iter().flatten() {
            let (so, to) = (
                p["source"]["object"].as_str().unwrap(),
                p["target"]["object"].as_str().unwrap(),
            );
            let (ss, ts) = (
                p["source_segments"][0].as_u64().unwrap() as usize,
                p["target_segments"][0].as_u64().unwrap() as usize,
            );
            let side = |o: &str, seg: usize| {
                let extraction = extractions[o].clone();
                let body: Vec<_> = extraction
                    .claims
                    .iter()
                    .filter(|c| c.anchors[0].field == crate::graph_v2::claims::Field::Body)
                    .cloned()
                    .collect();
                let claim = body[seg].clone();
                let idea = &ideas[o];
                let snapshot = Snapshot {
                    key: RevisionKey {
                        project: ProjectId("cg25-campaign".into()),
                        object: ObjectId(o.into()),
                        revision: RevisionId(idea.revision.clone()),
                    },
                    title: idea.title.clone(),
                    body: idea.body.clone(),
                };
                crate::graph_v2::classification::ClaimSource {
                    publication: crate::graph_v2::classification::fingerprint(&extraction),
                    snapshot,
                    extraction,
                    generation: 0,
                    claim,
                }
            };
            let (a, b) = (side(so, ss), side(to, ts));
            let input = Input {
                pair: crate::graph_v2::decision::Pair {
                    id: crate::graph_v2::classification::fingerprint(&(
                        &run_id,
                        &a.claim.id,
                        &b.claim.id,
                    )),
                    a: a.claim.id.clone(),
                    b: b.claim.id.clone(),
                    a_revision: a.snapshot.key.revision.clone(),
                    b_revision: b.snapshot.key.revision.clone(),
                },
                a,
                b,
                channels: std::collections::BTreeMap::from([(
                    crate::graph_v2::retrieval::Channel::SemanticClaim,
                    1,
                )]),
                coverage: crate::graph_v2::classification::Coverage {
                    partial_budget: false,
                    partial_claims: false,
                    missing_vectors: 0,
                    graph_truncated: false,
                    object_only_pairs: 0,
                },
                ontology_version: crate::graph_v2::ONTOLOGY_VERSION.into(),
                pipeline_version: crate::graph_v2::classification::PIPELINE.into(),
                policy_version: "cg25.targeted-blind-drex.1".into(),
                project_epoch: run_id.clone(),
            };
            input.validate().expect("valid targeted Drex input");
            drex_inputs.push((
                format!("{}|{}->{}", r["label"].as_str().unwrap(), so, to),
                input,
            ));
        }
    }
    let drex = providers.one.with_batch_limits(6, 65_536);
    let descriptor = drex.descriptor().clone();
    let drex_started = Instant::now();
    let drex_results: Vec<serde_json::Value> = runtime.block_on(async {
        let semaphore = Arc::new(tokio::sync::Semaphore::new(3));
        let mut set = crate::graph_v2_concurrency::TaskSet::default();
        for (n, chunk) in drex_inputs.chunks(6).enumerate() {
            let semaphore = semaphore.clone();
            let drex = &drex;
            let descriptor = &descriptor;
            let run_id = &run_id;
            set.push(async move {
                let _permit = semaphore.acquire_owned().await.unwrap();
                let request = Request {
                    id: crate::graph_v2::classification::fingerprint(&("cg25-sem-drex", run_id, n)),
                    stage: Stage::One,
                    inputs: chunk.iter().map(|(_, i)| i.clone()).collect(),
                    prior: vec![None; chunk.len()],
                    reasons: vec![vec![]; chunk.len()],
                };
                let t0 = Instant::now();
                let reply = drex.classify(&request).await;
                let latency = t0.elapsed().as_secs_f64();
                let labels: Vec<serde_json::Value> = match &reply {
                    Ok(c) => match parse(&c.bytes, &request.inputs, descriptor) {
                        Ok(answers) => chunk.iter().map(|(key, input)| serde_json::json!({"key": key,
                            "label": answers.get(&input.pair.id).and_then(|a| a.as_ref().ok()).map(|s| label(&s.judgement.verdict))})).collect(),
                        Err(e) => vec![serde_json::json!({"malformed": format!("{e:?}")})],
                    },
                    Err(e) => vec![serde_json::json!({"failure": format!("{:?}", e.reason)})],
                };
                serde_json::json!({"request": n, "pairs": chunk.len(), "latency_s": latency,
                    "input_tokens": reply.as_ref().ok().and_then(|c| c.input_tokens), "labels": labels})
            });
        }
        let mut done = Vec::new();
        while let Some(r) = set.next().await {
            done.push(r);
        }
        done
    });
    let (reported, unresolved) = usage.take();
    std::fs::write(out_dir.join("drex-targeted.json"), serde_json::to_vec_pretty(&serde_json::json!({
        "pairs": drex_inputs.len(), "requests": drex_results.len(), "wall_s": drex_started.elapsed().as_secs_f64(),
        "results": drex_results})).unwrap()).unwrap();
    std::fs::write(
        out_dir.join("meter.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
        "run_id": run_id, "reasoner_requests": results.len(), "drex_requests": drex_results.len(),
        "reported_microusd": reported, "unresolved_microusd": unresolved}))
        .unwrap(),
    )
    .unwrap();
    println!("CG25_SEM_DONE reasoner={} drex_requests={} drex_pairs={} reported_microusd={reported} unresolved={unresolved}",
        results.len(), drex_results.len(), drex_inputs.len());
}

/// Offline: re-apply the current native validator to the stored raw answers
/// of a campaign (no inference). Requests are rebuilt deterministically from
/// the frozen cases and groups.
#[test]
#[ignore = "offline re-validation of stored campaign answers"]
fn cg25_revalidate_campaign() {
    let dir =
        std::path::PathBuf::from(std::env::var_os("ARTHUR_CG25_SEM_OUT").expect("campaign dir"));
    let cases: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("ARTHUR_CG25_SEM_CASES").unwrap()).unwrap(),
    )
    .unwrap();
    let groups: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("ARTHUR_CG25_SEM_GROUPS").unwrap()).unwrap(),
    )
    .unwrap();
    let mut ideas = std::collections::BTreeMap::new();
    for case in cases["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        ideas.insert(
            format!("{id}#F"),
            campaign_idea(&format!("{id}#F"), &case["focus"]).0,
        );
        ideas.insert(
            format!("{id}#P"),
            campaign_idea(&format!("{id}#P"), &case["partner"]).0,
        );
    }
    for group in groups["groups"].as_array().unwrap() {
        let gid = group["id"].as_str().unwrap();
        ideas.insert(
            format!("{gid}#F"),
            campaign_idea(&format!("{gid}#F"), &group["focus"]).0,
        );
        for (i, v) in group["partners"].as_array().unwrap().iter().enumerate() {
            ideas.insert(
                format!("{gid}#P{i}"),
                campaign_idea(&format!("{gid}#P{i}"), v).0,
            );
        }
    }
    let input = std::fs::read_to_string(dir.join("reasoner-results.jsonl")).unwrap();
    let mut out = String::new();
    let mut changed = 0;
    for line in input.lines() {
        let mut row: serde_json::Value = serde_json::from_str(line).unwrap();
        let contract = if row["contract"] == "v2" {
            Contract::V2
        } else {
            Contract::V1
        };
        let partners: Vec<String> = row["partners"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let focus = partners[0].split('#').next().unwrap().to_string() + "#F";
        let request = rsn::Request {
            id: row["request_id"].as_str().unwrap().into(),
            focus: ideas[&focus].clone(),
            partners: partners
                .iter()
                .map(|p| rsn::Partner {
                    idea: ideas[p].clone(),
                    hints: vec![],
                    retry_feedback: Vec::new(),
                })
                .collect(),
        };
        if let Some(raw) = row.get("raw").filter(|r| !r.is_null()) {
            let bytes = serde_json::to_vec(raw).unwrap();
            let outcome = rsn::decode(&bytes)
                .map_err(|e| format!("{e:?}"))
                .and_then(|w| {
                    rsn::validate_with(contract, &request, &w).map_err(|e| format!("{e:?}"))
                });
            let new = outcome
                .as_ref()
                .ok()
                .map(|o| serde_json::to_value(o).unwrap());
            if new.as_ref() != row.get("outcome") {
                changed += 1;
            }
            row["outcome"] = new.unwrap_or(serde_json::Value::Null);
            row["validation_error"] = outcome
                .err()
                .map(serde_json::Value::from)
                .unwrap_or(serde_json::Value::Null);
        }
        out.push_str(&row.to_string());
        out.push('\n');
    }
    let target = dir.join("revalidated");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("reasoner-results.jsonl"), out).unwrap();
    for f in ["drex-targeted.json", "meter.json"] {
        let _ = std::fs::copy(dir.join(f), target.join(f));
    }
    println!("CG25_REVALIDATED rows_changed={changed}");
}

/// Synthetic cases, excluded from both prompts. A directed dependency is
/// scored only when its kind and orientation match after native validation.
fn luna_prerequisite_cases() -> Vec<(&'static str, rsn::Request, Option<bool>)> {
    let cases = [
        (
            "purpose",
            "Track sample shipments",
            "Build a tracker for the refrigerated sample shipments.",
            "Ship refrigerated samples",
            "Send refrigerated samples to the regional lab each week.",
            Some(true),
        ),
        (
            "reverse_direction",
            "Daily work permits",
            "Issue a daily work permit for each active site.",
            "Check active permits",
            "Show the valid daily permits before crews enter an active site.",
            Some(false),
        ),
        (
            "in_event",
            "Record instrument readings",
            "Record instrument readings during the evening calibration session.",
            "Run evening calibration",
            "Hold an evening calibration session for the instruments.",
            Some(true),
        ),
        (
            "options",
            "Team input on retest dates",
            "Ask the team to vote on the proposed retest dates.",
            "Propose retest dates",
            "Draft candidate dates for the next equipment retest.",
            Some(true),
        ),
        (
            "same_topic",
            "Glossary for calibration",
            "Publish a glossary of calibration terms.",
            "Run evening calibration",
            "Hold an evening calibration session for the instruments.",
            None,
        ),
        (
            "optional_help",
            "Ship laboratory samples",
            "Shipments can use the standard route sheet. Using the shared route planner is optional.",
            "Maintain the shared route planner",
            "Keep the shared route planner available to all departments.",
            None,
        ),
        (
            "different_referent",
            "Track frozen samples",
            "Build a tracker for frozen samples sent to the city lab.",
            "Ship refrigerated samples",
            "Send refrigerated samples to the regional lab each week.",
            None,
        ),
        (
            "sequence_only",
            "Review the rehearsal",
            "Review the rehearsal in the afternoon.",
            "Have lunch",
            "Schedule a midday lunch break for the rehearsal team.",
            None,
        ),
    ];
    cases
        .into_iter()
        .map(|(id, focus, focus_body, partner, partner_body, expected)| {
            let focus = campaign_idea(
                &format!("{id}#F"),
                &serde_json::json!({"title":focus, "body":focus_body}),
            )
            .0;
            let partner = campaign_idea(
                &format!("{id}#P"),
                &serde_json::json!({"title":partner, "body":partner_body}),
            )
            .0;
            let request = rsn::Request {
                id: uuid::Uuid::new_v4().to_string(),
                focus,
                partners: vec![rsn::Partner {
                    idea: partner,
                    hints: Vec::new(),
                    retry_feedback: Vec::new(),
                }],
            };
            (id, request, expected)
        })
        .collect()
}

#[test]
fn luna_prerequisite_eval_cases_fit_the_real_wire_format() {
    let cases = luna_prerequisite_cases();
    assert!(cases
        .iter()
        .any(|(_, _, expected)| *expected == Some(false)));
    assert!(cases.iter().any(|(_, _, expected)| expected.is_none()));
    for (id, request, _) in cases {
        request
            .validate()
            .unwrap_or_else(|error| panic!("{id}: {error:?}"));
        let input = rsn::wire_input(&request);
        assert!(
            !input["focus"]["segments"].as_array().unwrap().is_empty(),
            "{id}"
        );
        assert!(
            !input["partners"][0]["segments"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{id}"
        );
    }
}

#[test]
#[ignore = "owner-authorized Luna A/B qualification; dispatches paid requests"]
fn luna_prerequisite_prompt_ab() {
    use crate::graph_v2::ontology::RelationKind;
    use crate::providers::graph_app::AppReasoner;

    assert_eq!(
        std::env::var("ARTHUR_CG25_QUAL_APPROVED").as_deref(),
        Ok("YES")
    );
    let cases = luna_prerequisite_cases();
    let planned = (cases.len() * 2) as u32;
    let approved: u32 = std::env::var("ARTHUR_CG25_SEM_EXPECTED")
        .expect("predeclared request count")
        .parse()
        .unwrap();
    assert_eq!(approved, planned);
    let root = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_CG25_QUAL_ROOT").expect("qualification profile"),
    );
    assert!(root.is_absolute() && root.join("credentials").is_dir());
    let ai = AiService::new(
        AiConfigStore::new(root.join("ai/config.json")),
        Arc::new(FileSecretStore::new(root.join("credentials"))),
        None,
    );
    let meter = Arc::new(StepUsage::new(4_000_000, planned));
    let baseline = AppReasoner::luna_v2_for_qualification(&ai, meter.clone(), true).unwrap();
    let current = AppReasoner::luna_v2_for_qualification(&ai, meter.clone(), false).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut hits = [0; 2];
    let mut false_positives = [0; 2];

    runtime.block_on(async {
        for (index, (case, request, expected_focus)) in cases.iter().enumerate() {
            for arm in [index % 2, 1 - index % 2] {
                let reasoner = [&baseline, &current][arm];
                let mut request = request.clone();
                request.id = uuid::Uuid::new_v4().to_string();
                let completion = reasoner.reason(&request).await.unwrap_or_else(|error| {
                    panic!("{case} {}: {:?}", reasoner.descriptor().capability_version, error.reason)
                });
                let wire = rsn::decode(&completion.bytes).unwrap();
                let outcome = rsn::validate_with(Contract::V2, &request, &wire).unwrap();
                let dependencies: Vec<bool> = outcome.proposals.iter()
                    .filter(|proposal| proposal.kind == RelationKind::DependsOn)
                    .map(|proposal| proposal.source.object == request.focus.object)
                    .collect();
                if let Some(direction) = expected_focus {
                    hits[arm] += usize::from(dependencies == [*direction]);
                } else {
                    false_positives[arm] += usize::from(!dependencies.is_empty());
                }
                println!("{case} {} expected_focus={expected_focus:?} dependencies={dependencies:?} rejected={} unresolved={}",
                    reasoner.descriptor().capability_version, outcome.rejections.len(), outcome.unresolved.len());
            }
        }
    });
    println!("dependency hits baseline/current {hits:?}; false dependencies baseline/current {false_positives:?}");
    assert!(hits[1] >= hits[0] && false_positives[1] <= false_positives[0]);
}
