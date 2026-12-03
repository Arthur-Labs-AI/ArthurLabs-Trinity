//! CGv2.5 Phase 0 provider-aware concurrency.
//!
//! One limiter is shared by every stage of a worker. That lets the S1, S2 and
//! P4 operations aimed at one provider share a single in-flight ceiling.
//! Concurrency changes only *when* requests are dispatched. Each request is
//! still reserved, fenced, settled and recovered through the same durable
//! ledger as the serial path, and its unknown-attempt rules are unchanged.
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Ceiling per provider family, keyed by `Descriptor::provider`.
#[derive(Clone, Debug)]
pub(crate) struct ProviderLimiter {
    limits: BTreeMap<String, Arc<Semaphore>>,
    sizes: BTreeMap<String, usize>,
    default: usize,
    fallback: Arc<Semaphore>,
}

impl ProviderLimiter {
    pub(crate) fn new(
        limits: impl IntoIterator<Item = (&'static str, usize)>,
        default: usize,
    ) -> Self {
        let default = default.max(1);
        let mut map = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        for (provider, size) in limits {
            let size = size.max(1);
            map.insert(provider.to_owned(), Arc::new(Semaphore::new(size)));
            sizes.insert(provider.to_owned(), size);
        }
        Self {
            limits: map,
            sizes,
            default,
            fallback: Arc::new(Semaphore::new(default)),
        }
    }

    /// One request at a time for every provider. This is the historical behaviour
    /// and remains the default whenever the Phase 0 flag is off.
    pub(crate) fn serial() -> Self {
        Self::new([], 1)
    }

    /// Ceilings selected by the Phase 0c live ramp (24 November 2026):
    /// OpenCode Muse 8 (2.99 req/s sustained, p95 3.7 s, no throttling);
    /// Drex 3, because the account's 120 RPM window (measured: 121 accepted in
    /// any 60 s) caps sustained Drex at ~2 req/s and the adapter paces at
    /// 110 RPM; OpenAI embeddings 4 (one request per source).
    pub(crate) fn phase0() -> Self {
        Self::new([("drex", 3), ("opencode", 8), ("openai", 4)], 1)
    }

    fn semaphore(&self, provider: &str) -> &Arc<Semaphore> {
        self.limits.get(provider).unwrap_or(&self.fallback)
    }

    pub(crate) fn limit(&self, provider: &str) -> usize {
        self.sizes.get(provider).copied().unwrap_or(self.default)
    }

    pub(crate) fn try_acquire(&self, provider: &str) -> Option<OwnedSemaphorePermit> {
        self.semaphore(provider).clone().try_acquire_owned().ok()
    }

    pub(crate) async fn acquire(&self, provider: &str) -> OwnedSemaphorePermit {
        self.semaphore(provider)
            .clone()
            .acquire_owned()
            .await
            .expect("limiter semaphores are never closed")
    }
}

/// How one worker schedules evolution jobs for a project.
///
/// `max_running == 1` is the CGv2 / Phase 0a behaviour: one leased source job
/// at a time. A larger value enables the Phase 0b cross-source pipeline: several
/// source jobs hold leases at once and share *one* provider limiter, so Drex,
/// OpenCode and OpenAI can work on different sources simultaneously.
pub(crate) struct Schedule {
    pub limiter: ProviderLimiter,
    pub max_running: usize,
    /// Serializes the short native sections that read and claim shared state:
    /// impact invalidation, discovery-to-checkpoint planning (pair ownership)
    /// and outcome recording. It is never held across a provider request.
    pub plan_lock: tokio::sync::Mutex<()>,
    /// Provider family of P1 extraction, for the shared limiter. `None` keeps
    /// extraction outside the limiter (historical path).
    pub extraction_provider: Option<&'static str>,
    /// Provider family of embedding requests, for the shared limiter.
    pub embedding_provider: Option<&'static str>,
    /// Longest wait for another running job that owns a shared pair.
    pub shared_wait: std::time::Duration,
    /// CGv2.5 Phase 1a: S2 starts as soon as an eligible S1 answer exists.
    pub streaming: bool,
    /// CGv2.5 Phase 1a: affected-neighborhood discovery instead of the
    /// project-wide frontier wave.
    pub scoped_discovery: bool,
    /// CGv2.5 Phase 1c: escalated idea pairs go to the unified evidence
    /// reasoner instead of S2 + P4. Drex S1 remains the fast negative filter
    /// and the independent agreement signal.
    pub reasoner: Option<std::sync::Arc<dyn crate::graph_v2::reasoner::Reasoner>>,
    /// CGv2.5 Phase 1d: optional independent high-impact verifier. `None`
    /// keeps high-impact kinds at Possible; no provider is added implicitly.
    pub verifier: Option<std::sync::Arc<dyn crate::graph_v2::tiers::IndependentVerifier>>,
    /// Partners per reasoner request (1..=4).
    pub reasoner_batch: usize,
}

impl Schedule {
    pub(crate) fn serial() -> Self {
        Self::with_limiter(ProviderLimiter::serial())
    }

    /// Phase 0a: concurrency inside one job only.
    pub(crate) fn with_limiter(limiter: ProviderLimiter) -> Self {
        Self {
            limiter,
            max_running: 1,
            plan_lock: tokio::sync::Mutex::new(()),
            extraction_provider: None,
            embedding_provider: None,
            shared_wait: std::time::Duration::from_secs(600),
            streaming: false,
            scoped_discovery: false,
            reasoner: None,
            verifier: None,
            reasoner_batch: crate::graph_v2::reasoner::MAX_PARTNERS,
        }
    }

    /// Phase 0b: bounded cross-source pipeline.
    pub(crate) fn pipelined(
        limiter: ProviderLimiter,
        max_running: usize,
        extraction_provider: &'static str,
        embedding_provider: &'static str,
    ) -> Self {
        Self {
            max_running: max_running.max(1),
            extraction_provider: Some(extraction_provider),
            embedding_provider: Some(embedding_provider),
            ..Self::with_limiter(limiter)
        }
    }

    pub(crate) fn pipelining(&self) -> bool {
        self.max_running > 1
    }
}

/// A small unordered set of borrowed futures. It avoids a new dependency and
/// works with futures that borrow the store, providers and fences.
pub(crate) struct TaskSet<'a, T> {
    tasks: Vec<Pin<Box<dyn Future<Output = T> + Send + 'a>>>,
}

impl<'a, T> Default for TaskSet<'a, T> {
    fn default() -> Self {
        Self { tasks: Vec::new() }
    }
}

impl<'a, T> TaskSet<'a, T> {
    pub(crate) fn push(&mut self, future: impl Future<Output = T> + Send + 'a) {
        self.tasks.push(Box::pin(future));
    }

    pub(crate) fn len(&self) -> usize {
        self.tasks.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// The next completed future, or `None` when the set is empty.
    pub(crate) async fn next(&mut self) -> Option<T> {
        if self.tasks.is_empty() {
            return None;
        }
        std::future::poll_fn(|cx: &mut Context<'_>| {
            for index in 0..self.tasks.len() {
                if let Poll::Ready(value) = self.tasks[index].as_mut().poll(cx) {
                    drop(self.tasks.swap_remove(index));
                    return Poll::Ready(Some(value));
                }
            }
            Poll::Pending
        })
        .await
    }
}

/// Drive two futures to completion together and return both outputs.
pub(crate) async fn join2<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    let mut a = std::pin::pin!(a);
    let mut b = std::pin::pin!(b);
    let mut left = None;
    let mut right = None;
    std::future::poll_fn(|cx: &mut Context<'_>| {
        if left.is_none() {
            if let Poll::Ready(value) = a.as_mut().poll(cx) {
                left = Some(value);
            }
        }
        if right.is_none() {
            if let Poll::Ready(value) = b.as_mut().poll(cx) {
                right = Some(value);
            }
        }
        if left.is_some() && right.is_some() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    (left.expect("joined"), right.expect("joined"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
    }

    #[test]
    fn limiter_bounds_in_flight_work_per_provider_and_shares_it_across_callers() {
        runtime().block_on(async {
            let limiter = ProviderLimiter::new([("opencode", 2)], 1);
            let live = AtomicUsize::new(0);
            let peak = AtomicUsize::new(0);
            let mut set = TaskSet::default();
            for _ in 0..7 {
                let (limiter, live, peak) = (&limiter, &live, &peak);
                set.push(async move {
                    let _permit = limiter.acquire("opencode").await;
                    let now = live.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(now, Ordering::SeqCst);
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    live.fetch_sub(1, Ordering::SeqCst);
                });
            }
            while set.next().await.is_some() {}
            assert_eq!(peak.load(Ordering::SeqCst), 2);
            assert_eq!(limiter.limit("opencode"), 2);
            assert_eq!(limiter.limit("unknown"), 1);
            assert!(limiter.try_acquire("unknown").is_some());
        });
    }

    #[test]
    fn serial_limiter_is_one_everywhere() {
        let limiter = ProviderLimiter::serial();
        for provider in ["drex", "opencode", "openai", "other"] {
            assert_eq!(limiter.limit(provider), 1);
        }
        let held = limiter.try_acquire("drex").unwrap();
        assert!(
            limiter.try_acquire("opencode").is_none(),
            "serial shares one fallback slot"
        );
        drop(held);
    }

    #[test]
    fn task_set_returns_results_in_completion_order() {
        runtime().block_on(async {
            let mut set = TaskSet::default();
            for (value, delay) in [(1, 20u64), (2, 1), (3, 10)] {
                set.push(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                    value
                });
            }
            let mut order = Vec::new();
            while let Some(value) = set.next().await {
                order.push(value);
            }
            assert_eq!(order, vec![2, 3, 1]);
            assert!(set.is_empty());
        });
    }
}
