//! Durable diagnostic spend ledger for the application Cognitive Graph runs.
//!
//! One append-only SQLite file, `graph-diagnostic-spend.sqlite`, beside the main database. A *hold*
//! reserves money (or, with amount 0, marks a one-shot attempt); each finished step may append one
//! *settlement*. The ledger never deletes or rewrites a row, so a crash leaves every unresolved
//! reservation counted. The command layer sees only this typed interface: no connection and no
//! transaction leaves this module.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, TransactionBehavior};
use serde::Serialize;

/// The historical, fixed file name. Existing ledgers are opened in place, never recreated.
pub const LEDGER_FILE: &str = "graph-diagnostic-spend.sqlite";
/// The hold that freezes all further reservations after an accounting overrun.
const OVERRUN_HOLD: &str = "overrun";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerError {
    /// The file could not be opened, read or written.
    Storage,
    /// An accounting overrun froze the ledger.
    Frozen,
    /// The reservation would exceed the authorized ceiling.
    BudgetExhausted,
    /// A hold with that id already exists (idempotent one-shot attempts).
    AlreadyReserved,
}

/// Money committed so far, in micro-USD at the configured rates (not a provider invoice).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spend {
    pub reported_at_configured_rates_microusd: u64,
    pub unresolved_usage_microusd: u64,
    pub outstanding_reservations_microusd: u64,
    pub prior_unsettled_envelopes_microusd: u64,
    pub provider_invoice_microusd: Option<u64>,
}

impl Spend {
    pub fn committed(&self) -> u64 {
        self.reported_at_configured_rates_microusd
            + self.unresolved_usage_microusd
            + self.outstanding_reservations_microusd
            + self.prior_unsettled_envelopes_microusd
    }
}

/// A handle on the ledger file under one data root. Cheap to create; every operation opens the file.
#[derive(Debug, Clone)]
pub struct SpendLedger {
    path: PathBuf,
}

impl SpendLedger {
    pub fn at(data_root: &Path) -> Self {
        Self {
            path: data_root.join(LEDGER_FILE),
        }
    }

    fn open(&self) -> Result<Connection, LedgerError> {
        let db = Connection::open(&self.path).map_err(|_| LedgerError::Storage)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS holds (
        id TEXT PRIMARY KEY, reserved INTEGER NOT NULL CHECK(reserved >= 0)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS step_settlements (
        id TEXT PRIMARY KEY REFERENCES holds(id),
        reported INTEGER NOT NULL CHECK(reported >= 0),
        unresolved INTEGER NOT NULL CHECK(unresolved >= 0)
    ) STRICT;",
        )
        .map_err(|_| LedgerError::Storage)?;
        Ok(db)
    }

    /// Totals of everything reported, unresolved, reserved for running steps and prior envelopes.
    pub fn spend(&self) -> Result<Spend, LedgerError> {
        spend_in(&self.open()?)
    }

    pub fn is_frozen(&self) -> Result<bool, LedgerError> {
        frozen_in(&self.open()?)
    }

    /// Freezes the ledger (idempotent). Every later reservation is refused with `Frozen`.
    pub fn freeze(&self) -> Result<(), LedgerError> {
        self.open()?
            .execute(
                "INSERT OR IGNORE INTO holds VALUES(?1,0)",
                params![OVERRUN_HOLD],
            )
            .map(|_| ())
            .map_err(|_| LedgerError::Storage)
    }

    /// Whether a hold with this id exists, settled or not.
    pub fn is_reserved(&self, id: &str) -> Result<bool, LedgerError> {
        self.open()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM holds WHERE id=?1)",
                [id],
                |r| r.get(0),
            )
            .map_err(|_| LedgerError::Storage)
    }

    /// Reserves `amount` under `id` in one immediate transaction. `ceiling` of `None` is the owner's
    /// unlimited mode; with `Some(limit)` the reservation is refused when committed + amount > limit.
    pub fn reserve(&self, id: &str, amount: u64, ceiling: Option<u64>) -> Result<(), LedgerError> {
        let mut db = self.open()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| LedgerError::Storage)?;
        if frozen_in(&tx)? {
            return Err(LedgerError::Frozen);
        }
        if ceiling.is_some_and(|limit| {
            spend_in(&tx).map_or(true, |s| s.committed().saturating_add(amount) > limit)
        }) {
            return Err(LedgerError::BudgetExhausted);
        }
        let inserted = tx
            .execute(
                "INSERT OR IGNORE INTO holds VALUES(?1,?2)",
                params![id, amount as i64],
            )
            .map_err(|_| LedgerError::Storage)?;
        if inserted != 1 {
            return Err(LedgerError::AlreadyReserved);
        }
        tx.commit().map_err(|_| LedgerError::Storage)
    }

    /// Appends the settlement of a finished step. Only a `step:` hold of exactly `hold` micro-USD
    /// can be settled, and only once.
    pub fn settle_step(
        &self,
        id: &str,
        reported: u64,
        unresolved: u64,
        hold: u64,
    ) -> Result<(), LedgerError> {
        let changed = self
            .open()?
            .execute(
                "INSERT INTO step_settlements SELECT id,?2,?3 FROM holds WHERE id=?1 AND id GLOB 'step:*' AND reserved=?4",
                params![id, reported as i64, unresolved as i64, hold as i64],
            )
            .map_err(|_| LedgerError::Storage)?;
        if changed == 1 {
            Ok(())
        } else {
            Err(LedgerError::Storage)
        }
    }
}

fn frozen_in(db: &Connection) -> Result<bool, LedgerError> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM holds WHERE id=?1)",
        [OVERRUN_HOLD],
        |row| row.get(0),
    )
    .map_err(|_| LedgerError::Storage)
}

fn spend_in(db: &Connection) -> Result<Spend, LedgerError> {
    let (reported, unresolved, outstanding, prior) = db
        .query_row(
            "SELECT coalesce(sum(s.reported),0), coalesce(sum(s.unresolved),0),
                coalesce(sum(CASE WHEN s.id IS NULL AND h.id GLOB 'step:*' THEN h.reserved ELSE 0 END),0),
                coalesce(sum(CASE WHEN s.id IS NULL AND h.id NOT GLOB 'step:*' THEN h.reserved ELSE 0 END),0)
         FROM holds h LEFT JOIN step_settlements s ON h.id=s.id",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )
        .map_err(|_| LedgerError::Storage)?;
    let unsigned = |v: i64| u64::try_from(v).map_err(|_| LedgerError::Storage);
    Ok(Spend {
        reported_at_configured_rates_microusd: unsigned(reported)?,
        unresolved_usage_microusd: unsigned(unresolved)?,
        outstanding_reservations_microusd: unsigned(outstanding)?,
        prior_unsettled_envelopes_microusd: unsigned(prior)?,
        provider_invoice_microusd: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact schema and rows an earlier build wrote, created with raw SQL (not this module).
    fn legacy_ledger(root: &Path) {
        let db = Connection::open(root.join("graph-diagnostic-spend.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE holds (id TEXT PRIMARY KEY, reserved INTEGER NOT NULL CHECK(reserved >= 0)) STRICT;
             CREATE TABLE step_settlements (id TEXT PRIMARY KEY REFERENCES holds(id),
                reported INTEGER NOT NULL CHECK(reported >= 0), unresolved INTEGER NOT NULL CHECK(unresolved >= 0)) STRICT;
             INSERT INTO holds VALUES('historical', 20000);
             INSERT INTO holds VALUES('step:finished', 120000);
             INSERT INTO holds VALUES('step:interrupted', 120000);
             INSERT INTO holds VALUES('p1-marker', 0);
             INSERT INTO step_settlements VALUES('step:finished', 7000, 300);",
        )
        .unwrap();
    }

    #[test]
    fn an_existing_ledger_stays_readable_with_identical_totals() {
        let root = tempfile::tempdir().unwrap();
        legacy_ledger(root.path());
        let before = std::fs::read(root.path().join(LEDGER_FILE)).unwrap();
        let ledger = SpendLedger::at(root.path());
        let spend = ledger.spend().unwrap();
        assert_eq!(spend.reported_at_configured_rates_microusd, 7_000);
        assert_eq!(spend.unresolved_usage_microusd, 300);
        assert_eq!(spend.outstanding_reservations_microusd, 120_000);
        assert_eq!(spend.prior_unsettled_envelopes_microusd, 20_000);
        assert_eq!(spend.committed(), 147_300);
        assert!(ledger.is_reserved("step:interrupted").unwrap());
        assert!(ledger.is_reserved("p1-marker").unwrap());
        assert!(!ledger.is_reserved("never").unwrap());
        assert!(!ledger.is_frozen().unwrap());
        // Reading changed nothing, and the reserved interrupted step still counts after reopening.
        assert_eq!(
            std::fs::read(root.path().join(LEDGER_FILE)).unwrap(),
            before
        );
        assert_eq!(SpendLedger::at(root.path()).spend().unwrap(), spend);
    }

    #[test]
    fn the_schema_and_rows_are_unchanged_by_use() {
        let root = tempfile::tempdir().unwrap();
        legacy_ledger(root.path());
        let ledger = SpendLedger::at(root.path());
        ledger
            .reserve("step:new", 120_000, Some(5_000_000))
            .unwrap();
        ledger.settle_step("step:new", 100, 200, 120_000).unwrap();
        let db = Connection::open(root.path().join(LEDGER_FILE)).unwrap();
        let tables: Vec<String> = db
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(tables, ["holds", "step_settlements"]);
        let held: i64 = db
            .query_row("SELECT count(*) FROM holds", [], |r| r.get(0))
            .unwrap();
        assert_eq!(held, 5);
        assert_eq!(ledger.spend().unwrap().committed(), 147_300 + 300);
    }

    #[test]
    fn reservations_are_idempotent_budgeted_and_frozen_by_an_overrun() {
        let root = tempfile::tempdir().unwrap();
        let ledger = SpendLedger::at(root.path());
        ledger.reserve("a", 100, Some(150)).unwrap();
        assert_eq!(
            ledger.reserve("a", 0, Some(150)),
            Err(LedgerError::AlreadyReserved)
        );
        assert_eq!(
            ledger.reserve("b", 100, Some(150)),
            Err(LedgerError::BudgetExhausted)
        );
        ledger.reserve("b", 100, None).unwrap();
        ledger.freeze().unwrap();
        ledger.freeze().unwrap();
        assert!(ledger.is_frozen().unwrap());
        assert_eq!(ledger.reserve("c", 0, None), Err(LedgerError::Frozen));
    }

    #[test]
    fn a_step_settles_once_and_only_at_its_exact_hold() {
        let root = tempfile::tempdir().unwrap();
        let ledger = SpendLedger::at(root.path());
        ledger.reserve("step:x", 10, None).unwrap();
        assert_eq!(
            ledger.settle_step("step:x", 1, 0, 11),
            Err(LedgerError::Storage)
        );
        ledger.settle_step("step:x", 1, 0, 10).unwrap();
        assert_eq!(
            ledger.settle_step("step:x", 1, 0, 10),
            Err(LedgerError::Storage)
        );
        assert_eq!(
            ledger.settle_step("nope", 1, 0, 10),
            Err(LedgerError::Storage)
        );
    }

    #[test]
    fn concurrent_reservations_never_exceed_the_ceiling_or_repeat_an_id() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().to_path_buf();
        let handles: Vec<_> = (0..16)
            .map(|i| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    let ledger = SpendLedger::at(&dir);
                    // Eight distinct ids, each requested twice; ceiling admits only five of them.
                    ledger.reserve(&format!("hold-{}", i % 8), 100, Some(500))
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let ok = results.iter().filter(|r| r.is_ok()).count();
        assert_eq!(ok, 5, "{results:?}");
        assert_eq!(SpendLedger::at(&dir).spend().unwrap().committed(), 500);
    }
}
