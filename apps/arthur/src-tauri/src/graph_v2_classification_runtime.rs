//! Explicit native P3 runner. No commands, scheduler or edge writes.
use crate::graph_v2::classification::*;
use crate::storage::capture_store::CaptureStore;
use crate::storage::graph_v2_classification::{Accounting, Error, Result, RunReport, Work};
use std::collections::BTreeMap;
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

/// Also used by the isolated comparison harness to run a single stage.
pub(crate) async fn execute_stages(
    store: &CaptureStore,
    run: &str,
    one: &dyn Provider,
    two: &dyn Provider,
    stop: &AtomicBool,
    stages: &[Stage],
) -> Result<RunReport> {
    let manifest = store.semantic_manifest(run)?;
    if one.descriptor() != &manifest.one || two.descriptor() != &manifest.two {
        return Err(Failure::Malformed.into());
    }
    for stage in stages {
        let provider = match stage {
            Stage::One => one,
            Stage::Two => two,
        };
        // The durable request cap bounds retry loops and process restarts.
        for _ in 0..=manifest.policy.max_requests {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let work = match store.reserve_semantic_work(run, stage, provider.descriptor()) {
                Ok(Some(work)) => work,
                Ok(None) => break,
                Err(Error::Domain(
                    reason @ (Failure::Permission
                    | Failure::Budget
                    | Failure::Stale
                    | Failure::InvalidSource),
                )) => {
                    store.defer_semantic_stage(run, stage, reason)?;
                    break;
                }
                Err(error @ (Error::Project(_) | Error::Projection(_))) => {
                    store.defer_semantic_stage(run, stage, mapped_failure(&error))?;
                    break;
                }
                Err(error) => return Err(error),
            };
            let descriptor = provider.descriptor();
            let mut future = provider.classify(&work.request);
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(65);
            let response = loop {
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
            };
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
                        &work,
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
                            &work,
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
            store.finish_semantic_work(run, &work, descriptor, &results, &usage)?;
            if matches!(
                usage.failure,
                Some(
                    Failure::Cancelled
                        | Failure::Permission
                        | Failure::Stale
                        | Failure::UnknownAttempt
                        | Failure::CostOverrun
                )
            ) {
                break;
            }
        }
    }
    store.semantic_report(run)
}
