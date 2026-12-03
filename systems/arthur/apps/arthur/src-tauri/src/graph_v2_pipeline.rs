//! CGv2.5 Phase 0b cross-source pipeline driver.
//!
//! Several source jobs run at once. Each is an ordinary durably reserved step:
//! it holds its own lease, fence, plan and attempt ledgers, and its provider
//! usage is metered into its own step meter through `STEP_METER`, so the
//! caller can reserve and settle one durable hold per step exactly as the
//! serial worker does. All jobs share one provider-aware limiter, so Drex,
//! OpenCode and OpenAI work on different sources simultaneously without a
//! per-job semaphore.
use crate::graph_v2::app_usage::{StepUsage, STEP_METER};
use crate::graph_v2_concurrency::{Schedule, TaskSet};
use crate::storage::capture_store::CaptureStore;
use crate::storage::graph_v2_classification::Result;
use crate::storage::graph_v2_evolution::{Pipeline, State};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// One durably reserved step: the caller's hold identity and its usage meter.
pub(crate) struct Ticket {
    pub id: String,
    pub meter: Arc<StepUsage>,
}

/// What the caller decided after settling one finished step.
pub(crate) enum Control {
    Continue,
    /// Stop launching, let in-flight steps finish and settle, then return.
    Drain {
        outcome: &'static str,
        error: Option<&'static str>,
    },
}

#[derive(Debug, Default)]
pub(crate) struct Report {
    pub outcome: &'static str,
    pub error: Option<&'static str>,
    pub steps: usize,
    pub peak_running_steps: usize,
    /// Time spent with no step running because queued work was not yet due
    /// (retry backoff). Measured queue waiting, not provider latency.
    pub backoff_wait_ms: u128,
    /// Steps that found nothing claimable (every queued source running or not due).
    pub empty_claims: usize,
}

/// Wall-clock seconds, the default driver clock.
pub(crate) fn wall_clock() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

/// Drive the project's queue with up to `schedule.max_running` concurrent steps.
///
/// * `next_work` reports the earliest due time of queued work (`None`: empty).
/// * `begin` reserves a durable hold for one step and returns its ticket.
/// * `end` settles a finished step and may ask the driver to drain.
// Scheduler driver of the frozen pipeline: store, plan, callbacks and limits are independent inputs.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn drive<W, B, E>(
    store: &CaptureStore,
    project: &str,
    pipeline: &Pipeline<'_>,
    schedule: &Schedule,
    stop: &AtomicBool,
    now: &(dyn Fn() -> i64 + Sync),
    next_work: W,
    mut begin: B,
    mut end: E,
) -> Report
where
    W: Fn() -> std::result::Result<Option<i64>, &'static str>,
    B: FnMut() -> std::result::Result<Ticket, (&'static str, Option<&'static str>)>,
    E: FnMut(Ticket, &Result<Option<State>>) -> Control,
{
    let mut report = Report {
        outcome: "paused",
        ..Default::default()
    };
    let mut tasks: TaskSet<'_, (Ticket, usize, Result<Option<State>>)> = TaskSet::default();
    let mut draining = false;
    // A step that could not claim a lease means every claimable source is
    // running or not yet due. Launch nothing more until another step ends.
    let mut saturated = false;
    // "Nothing claimable" is terminal only when the empty claim was made with
    // no other step running (the serial worker's condition). An empty claim
    // made while every slot was busy says nothing once those steps finish.
    let mut terminal = false;
    loop {
        if stop.load(Ordering::Acquire) && !draining {
            report.outcome = "cancelled";
            draining = true;
        }
        while !draining && !saturated && tasks.len() < schedule.max_running {
            match next_work() {
                Ok(None) => break,
                Ok(Some(due)) if due > now() => break,
                Ok(Some(_)) => {}
                Err(code) => {
                    report.outcome = "failed";
                    report.error = Some(code);
                    draining = true;
                    break;
                }
            }
            let ticket = match begin() {
                Ok(ticket) => ticket,
                Err((outcome, error)) => {
                    report.outcome = outcome;
                    report.error = error;
                    draining = true;
                    break;
                }
            };
            let meter = ticket.meter.clone();
            let peers = tasks.len();
            report.steps += 1;
            tasks.push(async move {
                let result = STEP_METER
                    .scope(
                        meter,
                        store.step_evolution_with(project, now(), pipeline, stop, schedule),
                    )
                    .await;
                (ticket, peers, result)
            });
            report.peak_running_steps = report.peak_running_steps.max(tasks.len());
        }
        if tasks.is_empty() {
            if draining {
                break;
            }
            match next_work() {
                Ok(None) => break,
                Ok(Some(due)) if due > now() => {
                    let waited = std::time::Instant::now();
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    report.backoff_wait_ms += waited.elapsed().as_millis();
                    saturated = false;
                    continue;
                }
                // Work is due but a step launched alone could claim nothing:
                // the serial worker's terminal condition.
                Ok(Some(_)) if terminal => break,
                Ok(Some(_)) => {
                    saturated = false;
                    continue;
                }
                Err(code) => {
                    report.outcome = "failed";
                    report.error = Some(code);
                    break;
                }
            }
        }
        if let Ok(Some((ticket, peers, result))) =
            tokio::time::timeout(Duration::from_secs(1), tasks.next()).await
        {
            saturated = matches!(result, Ok(None));
            terminal = saturated && peers == 0;
            report.empty_claims += usize::from(saturated);
            if let Control::Drain { outcome, error } = end(ticket, &result) {
                if !draining {
                    report.outcome = outcome;
                    report.error = error;
                }
                draining = true;
            }
        }
    }
    if stop.load(Ordering::Acquire) && report.error.is_none() {
        report.outcome = "cancelled";
    }
    report
}
