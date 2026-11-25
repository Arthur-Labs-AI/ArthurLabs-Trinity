//! Usage for one durably reserved application step. A dispatched request keeps
//! its full bound until trustworthy usage arrives, even if its future is dropped.
use std::sync::{Arc, Mutex};

tokio::task_local! {
    /// The meter of the durably reserved step currently being polled. When a
    /// pipelined worker runs several steps at once, each step future is scoped
    /// with its own meter, so provider usage is attributed to the step (and the
    /// durable hold) that dispatched it. Without a scope, the shared meter the
    /// provider was built with is used, exactly as in the serial worker.
    pub(crate) static STEP_METER: Arc<StepUsage>;
}

#[derive(Default)]
struct Used {
    reported: u64,
    unresolved: u64,
    requests: u32,
}

pub(crate) struct StepUsage {
    cap: u64,
    request_cap: u32,
    used: Mutex<Used>,
}

impl StepUsage {
    pub(crate) fn new(cap: u64, request_cap: u32) -> Self {
        Self {
            cap,
            request_cap,
            used: Mutex::new(Used::default()),
        }
    }

    pub(crate) fn dispatch(&self, bound: u64) -> Option<Dispatch<'_>> {
        let scoped = STEP_METER
            .try_with(|meter| (!std::ptr::eq(Arc::as_ptr(meter), self)).then(|| meter.clone()))
            .ok()
            .flatten();
        match scoped {
            Some(meter) => {
                meter.admit(bound)?;
                Some(Dispatch {
                    usage: Meter::Owned(meter),
                    bound,
                })
            }
            None => {
                self.admit(bound)?;
                Some(Dispatch {
                    usage: Meter::Borrowed(self),
                    bound,
                })
            }
        }
    }

    fn admit(&self, bound: u64) -> Option<()> {
        let mut used = self.used.lock().ok()?;
        if used.requests >= self.request_cap
            || used
                .reported
                .saturating_add(used.unresolved)
                .saturating_add(bound)
                > self.cap
        {
            return None;
        }
        used.requests += 1;
        used.unresolved += bound;
        Some(())
    }

    pub(crate) fn take(&self) -> (u64, u64) {
        // A poisoned meter retains the whole durable envelope.
        let Ok(mut used) = self.used.lock() else {
            return (0, self.cap);
        };
        let previous = std::mem::take(&mut *used);
        (previous.reported, previous.unresolved)
    }
}

enum Meter<'a> {
    Borrowed(&'a StepUsage),
    Owned(Arc<StepUsage>),
}

pub(crate) struct Dispatch<'a> {
    usage: Meter<'a>,
    bound: u64,
}
impl Dispatch<'_> {
    pub(crate) fn report(self, cost: u64) {
        let meter = match &self.usage {
            Meter::Borrowed(meter) => *meter,
            Meter::Owned(meter) => meter.as_ref(),
        };
        if let Ok(mut used) = meter.used.lock() {
            used.reported = used.reported.saturating_add(cost);
            used.unresolved -= self.bound;
        }
    }
}

pub(crate) fn cost(input: u64, output: u64, input_rate: u64, output_rate: u64) -> u64 {
    let sum =
        u128::from(input) * u128::from(input_rate) + u128::from(output) * u128::from(output_rate);
    u64::try_from(sum.div_ceil(1_000_000)).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_steps_attribute_usage_to_their_own_meter() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let shared = Arc::new(StepUsage::new(1_000, 10));
        let a = Arc::new(StepUsage::new(500, 4));
        let b = Arc::new(StepUsage::new(500, 4));
        runtime.block_on(async {
            let step = |meter: Arc<StepUsage>, cost: u64| {
                let shared = shared.clone();
                STEP_METER.scope(meter, async move {
                    let dispatch = shared.dispatch(100).unwrap();
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    dispatch.report(cost);
                    let _unknown = shared.dispatch(50).unwrap();
                })
            };
            // Poll both scoped steps together (graph_v2 also builds standalone).
            let mut first = Box::pin(step(a.clone(), 7));
            let mut second = Box::pin(step(b.clone(), 11));
            let (mut done_a, mut done_b) = (false, false);
            std::future::poll_fn(|cx| {
                use std::future::Future;
                if !done_a {
                    done_a = first.as_mut().poll(cx).is_ready();
                }
                if !done_b {
                    done_b = second.as_mut().poll(cx).is_ready();
                }
                if done_a && done_b {
                    std::task::Poll::Ready(())
                } else {
                    std::task::Poll::Pending
                }
            })
            .await;
        });
        assert_eq!(a.take(), (7, 50));
        assert_eq!(b.take(), (11, 50));
        assert_eq!(
            shared.take(),
            (0, 0),
            "scoped usage never leaks into the shared meter"
        );
        // Outside any scope the provider's own meter is used, as before.
        shared.dispatch(30).unwrap().report(3);
        assert_eq!(shared.take(), (3, 0));
        // A scoped meter enforces its own step cap.
        let tight = Arc::new(StepUsage::new(100, 1));
        runtime.block_on(STEP_METER.scope(tight, async {
            assert!(shared.dispatch(60).is_some());
            assert!(
                shared.dispatch(10).is_none(),
                "request cap of the step applies"
            );
        }));
    }
}
