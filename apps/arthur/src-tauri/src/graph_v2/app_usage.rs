//! Usage for one durably reserved application step. A dispatched request keeps
//! its full bound until trustworthy usage arrives, even if its future is dropped.
use std::sync::Mutex;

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
        Some(Dispatch { usage: self, bound })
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

pub(crate) struct Dispatch<'a> {
    usage: &'a StepUsage,
    bound: u64,
}
impl Dispatch<'_> {
    pub(crate) fn report(self, cost: u64) {
        if let Ok(mut used) = self.usage.used.lock() {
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
