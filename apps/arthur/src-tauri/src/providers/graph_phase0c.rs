//! CGv2.5 Phase 0c live provider concurrency ramp (owner-authorized only).
//!
//! Sends frozen, real S2 (OpenCode Muse) or S1 (Drex) requests through the
//! production adapters at increasing concurrency. Every request is metered by
//! the adapter's usage meter and, for Muse, written to the protected provider
//! audit. Levels stop at the first throttle, timeout or latency inflation.
use crate::graph_v2::app_usage::StepUsage;
use crate::graph_v2::classification::{parse, Failure, Input, Provider, Request, Stage};
use crate::graph_v2::decision::EscalationReason;
use crate::providers::ai::AiService;
use crate::providers::ai_config::AiConfigStore;
use crate::providers::graph_app::Providers;
use crate::providers::secrets::FileSecretStore;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(serde::Serialize)]
struct Sample {
    level: usize,
    index: usize,
    queued_ms: u128,
    started_ms: u128,
    ended_ms: u128,
    outcome: String,
    valid_answers: usize,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

#[test]
#[ignore = "owner-authorized live provider ramp; dispatches paid requests"]
fn phase0c_provider_ramp() {
    let root = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_PHASE0C_RAMP_ROOT").expect("ramp profile"),
    );
    assert!(root.is_absolute() && root.join("credentials").is_dir());
    assert_eq!(
        std::env::var("ARTHUR_PHASE0C_APPROVED").as_deref(),
        Ok("YES")
    );
    let provider_name = std::env::var("ARTHUR_PHASE0C_PROVIDER").expect("opencode|drex");
    let levels: Vec<usize> = std::env::var("ARTHUR_PHASE0C_LEVELS")
        .expect("levels")
        .split(',')
        .map(|v| v.trim().parse().unwrap())
        .collect();
    let per_level: usize = std::env::var("ARTHUR_PHASE0C_PER_LEVEL")
        .unwrap_or("24".into())
        .parse()
        .unwrap();
    let out =
        std::path::PathBuf::from(std::env::var_os("ARTHUR_PHASE0C_OUT").expect("output path"));
    let raw: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("ARTHUR_PHASE0C_INPUTS").expect("frozen observations"))
            .unwrap(),
    )
    .unwrap();
    let inputs: Vec<Input> = raw
        .as_array()
        .unwrap()
        .iter()
        .map(|o| serde_json::from_value(o["payload"]["input"].clone()).unwrap())
        .collect();
    let drex = provider_name == "drex";
    let batch = if drex { 3 } else { 1 };
    let offset: usize = std::env::var("ARTHUR_PHASE0C_OFFSET")
        .unwrap_or("0".into())
        .parse()
        .unwrap();
    assert!(
        inputs.len() >= offset + levels.len() * per_level,
        "not enough distinct frozen pairs"
    );

    let ai = AiService::new(
        AiConfigStore::new(root.join("ai/config.json")),
        Arc::new(FileSecretStore::new(root.join("credentials"))),
        None,
    );
    let usage = Arc::new(StepUsage::new(u64::MAX / 4, u32::MAX));
    let providers = Providers::new(&ai, &usage, "opencode")
        .expect("configured providers")
        .with_audit(&root, "phase0c-ramp")
        .unwrap();
    let provider: &dyn Provider = if drex { &providers.one } else { &providers.two };
    let descriptor = provider.descriptor().clone();
    let run_id = uuid::Uuid::new_v4().to_string();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    // Skip pairs used by an earlier ramp so provider-side prompt caching cannot
    // flatter later levels.
    let mut cursor: usize = std::env::var("ARTHUR_PHASE0C_OFFSET")
        .unwrap_or("0".into())
        .parse()
        .unwrap();
    // "p95": stop on 1.5x p95 inflation (noisy at n=32). "throughput": stop on
    // throttle, timeout, or < 10% requests/s gain over the previous level.
    let rule = std::env::var("ARTHUR_PHASE0C_STOP").unwrap_or("p95".into());
    let mut previous_rps: Option<f64> = None;
    let mut samples = Vec::new();
    let mut summary = Vec::new();
    let mut baseline_p95: Option<f64> = None;
    let mut stopped = None;
    for &level in &levels {
        // Batch exactly like the native reservation: add pairs while the
        // adapter's wire body still fits, splitting oversized batches.
        let fits = |chunk: &[Input]| -> bool {
            if !drex {
                return true;
            }
            let probe = Request {
                id: "0".repeat(64),
                stage: Stage::One,
                inputs: chunk.to_vec(),
                prior: vec![None; chunk.len()],
                reasons: vec![vec![]; chunk.len()],
            };
            crate::providers::graph_drex::body(&probe, &descriptor).is_ok()
        };
        let mut chunks: Vec<Vec<Input>> = Vec::new();
        while chunks.len() < per_level {
            let mut chunk: Vec<Input> = Vec::new();
            while chunk.len() < batch && cursor < inputs.len() {
                chunk.push(inputs[cursor].clone());
                if !fits(&chunk) {
                    chunk.pop();
                    if chunk.is_empty() {
                        cursor += 1;
                        continue;
                    } // single pair too large: skipped
                    break;
                }
                cursor += 1;
            }
            assert!(!chunk.is_empty(), "frozen pairs exhausted");
            chunks.push(chunk);
        }
        let retries_before = providers
            .one
            .rate_limited
            .load(std::sync::atomic::Ordering::Relaxed);
        let pairs_in_level: usize = chunks.iter().map(Vec::len).sum();
        let level_started = Instant::now();
        let results = runtime.block_on(async {
            let semaphore = Arc::new(tokio::sync::Semaphore::new(level));
            let mut handles = Vec::new();
            for (index, chunk) in chunks.into_iter().enumerate() {
                let semaphore = semaphore.clone();
                let request = Request {
                    id: crate::graph_v2::classification::fingerprint(&(&run_id, level, index)),
                    stage: if drex { Stage::One } else { Stage::Two },
                    prior: vec![None; chunk.len()],
                    reasons: vec![vec![EscalationReason::LowConfidence]; chunk.len()],
                    inputs: chunk,
                };
                handles.push(async move {
                    let queued = level_started.elapsed();
                    let _permit = semaphore.acquire_owned().await.unwrap();
                    let started = level_started.elapsed();
                    let reply =
                        tokio::time::timeout(Duration::from_secs(65), provider.classify(&request))
                            .await;
                    let ended = level_started.elapsed();
                    (index, request, queued, started, ended, reply)
                });
            }
            let mut set = crate::graph_v2_concurrency::TaskSet::default();
            for handle in handles {
                set.push(handle);
            }
            let mut done = Vec::new();
            while let Some(item) = set.next().await {
                done.push(item);
            }
            done
        });
        let mut latencies = Vec::new();
        let mut waits = Vec::new();
        let (mut ok, mut throttled, mut timeouts, mut failed) = (0, 0, 0, 0);
        let mut first_start = f64::MAX;
        let mut last_end = 0.0f64;
        for (index, request, queued, started, ended, reply) in results {
            let (outcome, valid, input_tokens, output_tokens) = match reply {
                Err(_) => {
                    timeouts += 1;
                    ("timeout".to_string(), 0, None, None)
                }
                Ok(Err(error)) => {
                    if matches!(
                        error.reason,
                        Failure::ProviderRateLimit
                            | Failure::ProviderQuota
                            | Failure::ProviderThrottled
                    ) {
                        throttled += 1;
                    } else if error.reason == Failure::Timeout {
                        timeouts += 1;
                    } else {
                        failed += 1;
                    }
                    (
                        format!("{:?}", error.reason),
                        0,
                        error.input_tokens,
                        error.output_tokens,
                    )
                }
                Ok(Ok(completion)) => {
                    let valid = parse(&completion.bytes, &request.inputs, &descriptor)
                        .map(|answers| answers.values().filter(|a| a.is_ok()).count())
                        .unwrap_or(0);
                    if valid == request.inputs.len() {
                        ok += 1
                    } else {
                        failed += 1
                    }
                    (
                        "ok".to_string(),
                        valid,
                        completion.input_tokens,
                        completion.output_tokens,
                    )
                }
            };
            latencies.push((ended - started).as_secs_f64());
            waits.push((started - queued).as_secs_f64());
            first_start = first_start.min(started.as_secs_f64());
            last_end = last_end.max(ended.as_secs_f64());
            samples.push(Sample {
                level,
                index,
                queued_ms: queued.as_millis(),
                started_ms: started.as_millis(),
                ended_ms: ended.as_millis(),
                outcome,
                valid_answers: valid,
                input_tokens,
                output_tokens,
            });
        }
        latencies.sort_by(|a, b| a.partial_cmp(b).unwrap());
        waits.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let wall = last_end - first_start;
        let p50 = percentile(&latencies, 0.50);
        let p95 = percentile(&latencies, 0.95);
        let entry = serde_json::json!({
            "level": level, "requests": per_level, "pairs": pairs_in_level,
            "ok": ok, "throttled": throttled, "timeouts": timeouts, "other_failures": failed,
            "wall_s": wall, "requests_per_s": per_level as f64 / wall, "pairs_per_s": pairs_in_level as f64 / wall,
            "p50_s": p50, "p95_s": p95, "max_s": latencies.last().copied().unwrap_or(0.0),
            "queue_wait_p50_s": percentile(&waits, 0.5), "queue_wait_p95_s": percentile(&waits, 0.95),
            "drex_429_retries": providers.one.rate_limited.load(std::sync::atomic::Ordering::Relaxed) - retries_before,
        });
        println!("CG25_RAMP {entry}");
        summary.push(entry);
        let base = *baseline_p95.get_or_insert(p95);
        if throttled > 0 || timeouts > 0 || providers.throttle.get().is_some() {
            stopped = Some(format!("level {level}: throttle or timeout"));
            break;
        }
        let rps = per_level as f64 / wall;
        if rule == "p95" && p95 > 1.5 * base {
            stopped = Some(format!(
                "level {level}: p95 {p95:.2}s > 1.5x baseline {base:.2}s"
            ));
            break;
        }
        if rule == "throughput" && previous_rps.is_some_and(|prev| rps < 1.10 * prev) {
            stopped = Some(format!(
                "level {level}: {rps:.3} req/s < 1.10x previous {:.3}",
                previous_rps.unwrap()
            ));
            break;
        }
        previous_rps = Some(rps);
    }
    let (reported, unresolved) = usage.take();
    let report = serde_json::json!({
        "provider": provider_name, "descriptor": descriptor.key(), "run_id": run_id, "stop_rule": rule, "offset": offset,
        "levels": summary, "stopped": stopped,
        "meter": {"reported_microusd": reported, "unresolved_microusd": unresolved},
        "samples": samples,
    });
    std::fs::write(&out, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!(
        "CG25_RAMP_DONE stopped={:?} meter_reported={reported} unresolved={unresolved}",
        report["stopped"]
    );
}
