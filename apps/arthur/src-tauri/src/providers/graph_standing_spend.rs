//! Provider-side adapter over the durable standing ledger in `storage` (no SQLite here).
use super::*;
use crate::storage::graph_standing_spend as ledger;
use ledger::{AttemptBound, StandingError};

pub(super) struct StandingRun(ledger::StandingRun);

pub(super) fn location() -> PathBuf {
    ledger::location()
}

fn failure(error: StandingError) -> Failure {
    match error {
        StandingError::Budget => Failure::Budget,
        StandingError::NotConfigured => Failure::NotConfigured,
        StandingError::Permission => Failure::Permission,
        StandingError::Unavailable => Failure::Unavailable,
    }
}

impl StandingRun {
    pub(super) fn open(
        root: &Path,
        id: &str,
        material: &str,
        ceiling: u64,
        scheduled: u64,
    ) -> Result<Self, Failure> {
        ledger::StandingRun::open(root, id, material, ceiling, scheduled)
            .map(Self)
            .map_err(failure)
    }

    pub(super) fn reserve(
        &mut self,
        number: u64,
        id: &str,
        scope: &str,
        stage: &str,
        bound: Bound,
        amount: u64,
    ) -> Result<(), Failure> {
        let bound = AttemptBound {
            provider: bound.provider,
            model: bound.model,
            input: bound.input,
            output: bound.output,
            input_rate: bound.input_rate,
            output_rate: bound.output_rate,
        };
        self.0
            .reserve(number, id, scope, stage, &bound, amount)
            .map_err(failure)
    }

    pub(super) fn observe(
        &mut self,
        number: u64,
        input: Option<u64>,
        output: Option<u64>,
        charge: Option<u64>,
        diagnostic: Option<&str>,
    ) {
        self.0.observe(number, input, output, charge, diagnostic)
    }
}
