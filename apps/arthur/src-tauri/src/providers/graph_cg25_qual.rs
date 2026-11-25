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
        Verdict::Classified(Label::Relation { kind, direction }) => format!("{kind:?}/{direction:?}"),
        Verdict::Classified(Label::NoRelation { .. }) => "no_relation".into(),
        Verdict::Abstain => "abstain".into(),
        Verdict::Failed(f) => format!("failed:{f:?}"),
    }
}

#[test]
#[ignore = "owner-authorized CGv2.5 qualification; dispatches paid Drex requests"]
fn cg25_drex_batch_probe() {
    assert_eq!(std::env::var("ARTHUR_CG25_QUAL_APPROVED").as_deref(), Ok("YES"));
    let root = std::path::PathBuf::from(std::env::var_os("ARTHUR_CG25_QUAL_ROOT").expect("qualification profile"));
    assert!(root.is_absolute() && root.join("credentials").is_dir());
    let out = std::path::PathBuf::from(std::env::var_os("ARTHUR_CG25_QUAL_OUT").expect("output path"));
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(std::env::var_os("ARTHUR_CG25_QUAL_INPUTS").expect("inputs")).unwrap()).unwrap();
    let records = raw.as_array().unwrap().clone();
    let inputs: Vec<Input> = records.iter().map(|r| serde_json::from_value(r["payload"]["input"].clone()).unwrap()).collect();
    let sizes: Vec<usize> = std::env::var("ARTHUR_CG25_QUAL_SIZES").unwrap_or("3,3,6,8".into())
        .split(',').map(|v| v.trim().parse().unwrap()).collect();
    let max_bytes: usize = std::env::var("ARTHUR_CG25_QUAL_MAX_BYTES").unwrap_or("65536".into()).parse().unwrap();

    let ai = AiService::new(
        AiConfigStore::new(root.join("ai/config.json")),
        Arc::new(FileSecretStore::new(root.join("credentials"))),
        None,
    );
    let usage = Arc::new(StepUsage::new(u64::MAX / 4, u32::MAX));
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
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
                    let body_ok = crate::providers::graph_drex::body(&request, drex.descriptor()).is_ok();
                    let reply = tokio::time::timeout(Duration::from_secs(90), drex.classify(&request)).await;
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
        let (mut complete, mut malformed, mut failed, mut decisions, mut anchors_bad) = (0, 0, 0, 0usize, 0usize);
        let mut latencies = Vec::new();
        for (index, request, body_ok, t0, t1, reply) in results {
            latencies.push((t1 - t0).as_secs_f64());
            let outcome = match reply {
                Err(_) => { failed += 1; "timeout".to_string() }
                Ok(Err(e)) => { failed += 1; format!("{:?}{}", e.reason, if body_ok { "" } else { " (request over byte cap)" }) }
                Ok(Ok(completion)) => match parse(&completion.bytes, &request.inputs, &descriptor) {
                    Err(e) => { malformed += 1; format!("malformed:{e:?}") }
                    Ok(answers) => {
                        let mut ok_here = 0;
                        for input in &request.inputs {
                            match answers.get(&input.pair.id) {
                                Some(Ok(semantic)) => {
                                    ok_here += 1;
                                    labels.insert(input.pair.id.clone(), label(&semantic.judgement.verdict));
                                }
                                Some(Err(_)) => anchors_bad += 1,
                                None => {}
                            }
                        }
                        decisions += ok_here;
                        if ok_here == request.inputs.len() { complete += 1 }
                        format!("ok:{ok_here}/{}", request.inputs.len())
                    }
                },
            };
            samples.push(serde_json::json!({"round": round, "size": size, "index": index,
                "pairs": request.inputs.len(), "latency_s": (t1 - t0).as_secs_f64(), "outcome": outcome}));
        }
        latencies.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p = |q: f64| latencies[((q * latencies.len() as f64).ceil() as usize).clamp(1, latencies.len()) - 1];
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
