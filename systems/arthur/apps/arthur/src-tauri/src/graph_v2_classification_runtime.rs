//! Explicit native P3 runner. No commands, scheduler or edge writes.
use crate::graph_v2::classification::*;
use crate::graph_v2_concurrency::{ProviderLimiter, TaskSet};
use crate::storage::capture_store::CaptureStore;
use crate::storage::graph_v2_classification::{Accounting, Error, Result, RunReport, Work};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

fn accounting(
    descriptor: &Descriptor,
    work: &Work,
    input: Option<u64>,
    output: Option<u64>,
    failure: Option<Failure>,
) -> Accounting {
    let actual = input.zip(output).map(|(input, output)| {
        let cost = (input as u128) * (descriptor.input_microusd_per_million as u128)
            + (output as u128) * (descriptor.output_microusd_per_million as u128);
        u64::try_from(cost.div_ceil(1_000_000)).unwrap_or(u64::MAX)
    });
    Accounting {
        request_id: work.request.id.clone(),
        stage: work.request.stage.clone(),
        candidates: work
            .request
            .inputs
            .iter()
            .map(|i| i.pair.id.clone())
            .collect(),
        cost_basis: if actual.is_some() {
            "configured_rate_reported_tokens"
        } else {
            "reserved_unknown_usage"
        }
        .into(),
        reported_model: None,
        input_tokens: input,
        output_tokens: output,
        charged_microusd: actual.unwrap_or(work.reservation),
        estimated: actual.is_none(),
        failure,
    }
}
fn mapped_failure(error: &Error) -> Failure {
    match error {
        Error::Domain(reason) => *reason,
        Error::Project(_) | Error::Projection(_) => Failure::Stale,
        Error::Storage(_) => Failure::UnknownAttempt,
    }
}
pub(crate) async fn execute(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
) -> Result<RunReport> {
    execute_stages(store, run, one, two, stop, &[Stage::One, Stage::Two]).await
}

/// CGv2.5 Phase 0: the same run with a provider-aware in-flight ceiling.
pub(crate) async fn execute_with(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
    limiter: &ProviderLimiter,
) -> Result<RunReport> {
    execute_stages_with(
        store,
        run,
        one,
        two,
        stop,
        &[Stage::One, Stage::Two],
        limiter,
    )
    .await
}

/// Also used by the isolated comparison harness to run a single stage.
pub(crate) async fn execute_stages(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
    stages: &[Stage],
) -> Result<RunReport> {
    execute_stages_with(
        store,
        run,
        one,
        two,
        stop,
        stages,
        &ProviderLimiter::serial(),
    )
    .await
}

/// Stage outcome of one dispatched request, before settlement.
type Dispatched = (Work, std::result::Result<Completion, ProviderFailure>);

/// Dispatch one reserved request. The permit is held until the provider future
/// finishes, so the limiter bounds actual in-flight provider work.
async fn dispatch(
    store: &CaptureStore,
    run: &str,
    provider: &dyn Provider,
    stop: &AtomicBool,
    work: Work,
    permit: tokio::sync::OwnedSemaphorePermit,
) -> Dispatched {
    let descriptor = provider.descriptor();
    let response = {
        let mut future = provider.classify(&work.request);
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(65);
        loop {
            // A response that already arrived is settled with its real usage,
            // even when a stop, revocation or deadline is observed in the same
            // tick. Only a genuinely outstanding request becomes uncertain.
            if let Ok(response) = tokio::time::timeout(std::time::Duration::ZERO, &mut future).await
            {
                break response;
            }
            if stop.load(Ordering::Relaxed) {
                break Err(ProviderFailure {
                    reason: Failure::Cancelled,
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            if let Err(error) = store.check_semantic_work(run, &work, descriptor) {
                break Err(ProviderFailure {
                    reason: mapped_failure(&error),
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            if tokio::time::Instant::now() >= deadline {
                break Err(ProviderFailure {
                    reason: Failure::Timeout,
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            if let Ok(response) =
                tokio::time::timeout(std::time::Duration::from_millis(50), &mut future).await
            {
                break response;
            }
        }
    };
    drop(permit);
    (work, response)
}

/// Parse, account and durably settle one dispatched request. Returns true when
/// the failure must halt further dispatch for this stage.
fn settle(
    store: &CaptureStore,
    run: &str,
    descriptor: &Descriptor,
    work: &Work,
    response: std::result::Result<Completion, ProviderFailure>,
) -> Result<bool> {
    let (results, mut usage) = match response {
        Ok(output) => {
            let model = descriptor.revision.as_deref().unwrap_or(&descriptor.model);
            let matched = if descriptor.revision.is_some() {
                output.reported_model == model
            } else {
                crate::providers::chat::model_matches(&output.reported_model, model)
            };
            let parsed = if matched {
                parse(&output.bytes, &work.request.inputs, descriptor)
            } else {
                Err(Failure::ModelMismatch)
            };
            let decode_failure = parsed.as_ref().err().copied();
            let all = parsed.unwrap_or_else(|reason| {
                work.request
                    .inputs
                    .iter()
                    .map(|input| (input.pair.id.clone(), Err(reason)))
                    .collect()
            });
            let mut usage = accounting(
                descriptor,
                work,
                output.input_tokens,
                output.output_tokens,
                decode_failure,
            );
            usage.reported_model = Some(output.reported_model);
            (all, usage)
        }
        Err(error) => {
            let all = work
                .request
                .inputs
                .iter()
                .map(|input| (input.pair.id.clone(), Err(error.reason)))
                .collect::<BTreeMap<_, _>>();
            (
                all,
                accounting(
                    descriptor,
                    work,
                    error.input_tokens,
                    error.output_tokens,
                    Some(error.reason),
                ),
            )
        }
    };
    if usage.charged_microusd > work.reservation
        || usage
            .output_tokens
            .is_some_and(|tokens| tokens > u64::from(descriptor.max_output_tokens))
        || usage.input_tokens.is_some_and(|tokens| {
            tokens > work.token_reservation - u64::from(descriptor.max_output_tokens)
        })
        || usage
            .input_tokens
            .zip(usage.output_tokens)
            .is_some_and(|(a, b)| {
                a.checked_add(b)
                    .is_none_or(|tokens| tokens > work.token_reservation)
            })
    {
        usage.failure = Some(Failure::CostOverrun);
    }
    store.finish_semantic_work(run, work, descriptor, &results, &usage)?;
    Ok(matches!(
        usage.failure,
        Some(
            Failure::Cancelled
                | Failure::Permission
                | Failure::Stale
                | Failure::UnknownAttempt
                | Failure::CostOverrun
        )
    ))
}

/// Concurrent stage executor. With `ProviderLimiter::serial()` it dispatches
/// exactly one request at a time, matching the historical runner.
///
/// Invariants under concurrency:
/// - every request is reserved durably before dispatch and settled exactly once;
/// - a candidate already in flight *in this executor* is skipped, never marked
///   unknown; after a crash the in-memory set is empty, so unsettled requests
///   still become `UnknownAttempt` and are never resent automatically;
/// - a halting failure stops new dispatch, and requests already in flight are
///   drained and settled before the stage returns;
/// - the durable request cap still bounds total dispatches per run.
pub(crate) async fn execute_stages_with(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
    stages: &[Stage],
    limiter: &ProviderLimiter,
) -> Result<RunReport> {
    execute_lanes(store, run, one, two, stop, stages, limiter, false).await
}

/// CGv2.5 Phase 1a: S1 and S2 run as concurrent lanes. A candidate becomes
/// S2-eligible as soon as its own S1 answer settles and escalates, instead of
/// after every Drex batch of the run. Both lanes share the provider limiter.
pub(crate) async fn execute_streaming(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
    limiter: &ProviderLimiter,
) -> Result<RunReport> {
    execute_lanes(
        store,
        run,
        one,
        two,
        stop,
        &[Stage::One, Stage::Two],
        limiter,
        true,
    )
    .await
}

struct Lane<'p> {
    stage: Stage,
    provider: &'p dyn Provider,
    ceiling: usize,
    in_flight: BTreeSet<String>,
    active: usize,
    reservations: u32,
    exhausted: bool,
    halted: bool,
}

#[allow(clippy::too_many_arguments)]
async fn execute_lanes(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
    stages: &[Stage],
    limiter: &ProviderLimiter,
    streaming: bool,
) -> Result<RunReport> {
    let manifest = store.semantic_manifest(run)?;
    if one.descriptor() != &manifest.one || two.descriptor() != &manifest.two {
        return Err(Failure::Malformed.into());
    }
    let mut lanes: Vec<Lane<'_>> = stages
        .iter()
        .map(|stage| {
            let provider = match stage {
                Stage::One => one,
                Stage::Two => two,
            };
            Lane {
                stage: stage.clone(),
                provider,
                ceiling: limiter.limit(&provider.descriptor().provider).max(1),
                in_flight: BTreeSet::new(),
                active: 0,
                reservations: 0,
                exhausted: false,
                halted: false,
            }
        })
        .collect();
    let has_s1 = stages.contains(&Stage::One);
    let mut tasks: TaskSet<'_, (usize, Dispatched)> = TaskSet::default();
    let mut fatal: Option<Error> = None;
    loop {
        for index in 0..lanes.len() {
            // Without streaming, a later lane starts only when every earlier
            // lane is finished (the historical sequential stages).
            if !streaming
                && lanes[..index]
                    .iter()
                    .any(|l| !(l.halted || l.exhausted) || l.active > 0)
            {
                break;
            }
            let require_s1 = streaming && has_s1 && lanes[index].stage == Stage::Two;
            loop {
                let lane = &mut lanes[index];
                if lane.exhausted || lane.halted || lane.active >= lane.ceiling {
                    break;
                }
                if stop.load(Ordering::Relaxed) {
                    lane.halted = true;
                    break;
                }
                // The durable request cap bounds retry loops and process restarts.
                if lane.reservations > manifest.policy.max_requests {
                    lane.exhausted = true;
                    break;
                }
                let family = lane.provider.descriptor().provider.clone();
                let permit = match limiter.try_acquire(&family) {
                    Some(permit) => permit,
                    None if tasks.is_empty() => limiter.acquire(&family).await,
                    None => break,
                };
                let lane = &mut lanes[index];
                let descriptor = lane.provider.descriptor();
                match store.reserve_semantic_work_streaming(
                    run,
                    &lane.stage,
                    descriptor,
                    &lane.in_flight,
                    require_s1,
                ) {
                    Ok(Some(work)) => {
                        lane.reservations += 1;
                        lane.active += 1;
                        lane.in_flight.insert(work.request.id.clone());
                        let provider = lane.provider;
                        tasks.push(async move {
                            (
                                index,
                                dispatch(store, run, provider, stop, work, permit).await,
                            )
                        });
                    }
                    Ok(None) => lane.exhausted = true,
                    Err(Error::Domain(
                        reason @ (Failure::Permission
                        | Failure::Budget
                        | Failure::Stale
                        | Failure::InvalidSource),
                    )) => {
                        if let Err(error) = store.defer_semantic_stage(run, &lane.stage, reason) {
                            fatal = Some(error);
                        }
                        lane.halted = true;
                    }
                    Err(error @ (Error::Project(_) | Error::Projection(_))) => {
                        if let Err(error) =
                            store.defer_semantic_stage(run, &lane.stage, mapped_failure(&error))
                        {
                            fatal = Some(error);
                        }
                        lane.halted = true;
                    }
                    Err(error) => {
                        fatal = Some(error);
                        lane.halted = true;
                    }
                }
            }
        }
        let Some((index, (work, response))) = tasks.next().await else {
            break;
        };
        let lane = &mut lanes[index];
        lane.in_flight.remove(&work.request.id);
        lane.active -= 1;
        let settled_stage = lane.stage.clone();
        let descriptor = lane.provider.descriptor();
        match settle(store, run, descriptor, &work, response) {
            Ok(true) => lanes[index].halted = true,
            Ok(false) => {}
            Err(error) => {
                // Keep draining so every dispatched request is settled.
                fatal.get_or_insert(error);
                lanes[index].halted = true;
            }
        }
        // A settled request can make a bounded retry eligible again; a settled
        // S1 answer can make new S2 work eligible.
        lanes[index].exhausted = false;
        if settled_stage == Stage::One {
            for lane in lanes.iter_mut().filter(|l| l.stage == Stage::Two) {
                lane.exhausted = false;
            }
        }
    }
    if let Some(error) = fatal {
        return Err(error);
    }
    store.semantic_report(run)
}
