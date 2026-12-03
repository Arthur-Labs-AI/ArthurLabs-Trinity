//! The one write choke point of the store.
//!
//! Every production write to the observed tables goes through `journaled_write`. When the
//! journal is active the closure runs inside the kernel (one journal event per call,
//! committed with the domain rows); otherwise it runs in a plain immediate transaction,
//! exactly as before. The closure gets a `WriteScope`; domain code reaches the connection
//! only through `WriteScope::domain`, so a failed domain step marks the journal event as
//! failed and the whole transaction rolls back.
use super::storage::{JournalCore, JournalError, JournalTx, Limits};
use crate::storage::capture_store::{CaptureStore, StoreError};
use rusqlite::{Connection, TransactionBehavior};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Holds the store's journal for the life of the process once it is activated, and whether the
/// store has fallen back to recovery mode (journal off, observers removed).
#[derive(Default)]
pub(in crate::storage) struct JournalSlot {
    core: OnceLock<JournalCore>,
    recovered: AtomicBool,
}

/// Why the journal itself (not the domain step) refused or lost a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::storage) enum JournalFailure {
    Unavailable,
    StorageFull,
    StorageIo,
    /// The commit outcome is unknown; reconcile by event identity before retrying.
    Uncertain,
    Rejected,
}

/// Domain errors pass through unchanged; everything else is named separately.
#[derive(Debug)]
pub(in crate::storage) enum JournaledError<E> {
    Domain(E),
    Journal(JournalFailure),
    Database(rusqlite::Error),
}

impl<E: From<StoreError>> JournaledError<E> {
    /// Fold into the caller's own error type. Journal refusals keep the SQLite meaning
    /// callers already classify (full disk, I/O) and otherwise become named store errors.
    pub(in crate::storage) fn flatten(self) -> E {
        let sqlite = |code: i32| {
            StoreError::Database(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(code),
                None,
            ))
        };
        match self {
            Self::Domain(e) => e,
            Self::Database(e) => StoreError::Database(e).into(),
            Self::Journal(JournalFailure::Unavailable) => StoreError::Poisoned.into(),
            Self::Journal(JournalFailure::StorageFull) => sqlite(rusqlite::ffi::SQLITE_FULL).into(),
            Self::Journal(JournalFailure::StorageIo) => sqlite(rusqlite::ffi::SQLITE_IOERR).into(),
            Self::Journal(f) => StoreError::Corrupt(format!("journal {f:?}")).into(),
        }
    }
}

pub(in crate::storage) struct WriteScope<'a, 'tx> {
    tx: Option<&'a mut JournalTx<'tx>>,
    conn: Option<&'a Connection>,
}
impl WriteScope<'_, '_> {
    /// Run one domain step on the transaction's connection.
    pub(in crate::storage) fn domain<T, E>(
        &mut self,
        work: impl FnOnce(&Connection) -> Result<T, E>,
    ) -> Result<T, E> {
        match (&mut self.tx, self.conn) {
            (Some(tx), _) => tx.with_domain(work),
            (None, Some(conn)) => work(conn),
            (None, None) => unreachable!("a write scope always has a connection"),
        }
    }
}

pub(super) fn failure(error: JournalError) -> JournalFailure {
    match error {
        JournalError::StorageFull(_) => JournalFailure::StorageFull,
        JournalError::StorageIo(_) => JournalFailure::StorageIo,
        JournalError::CommitUncertain(_) | JournalError::MutationUncertain { .. } => {
            JournalFailure::Uncertain
        }
        JournalError::Unavailable => JournalFailure::Unavailable,
        _ => JournalFailure::Rejected,
    }
}

impl CaptureStore {
    /// Turn the journal on for this store. Idempotent. `anchor_path` is the external tip
    /// anchor that lets the incarnation survive restarts.
    pub(in crate::storage) fn activate_journal(
        &self,
        limits: Limits,
        anchor_path: Option<std::path::PathBuf>,
    ) -> Result<(), JournalFailure> {
        if self.journal.core.get().is_some() {
            return Ok(());
        }
        let core = JournalCore::open(&self.connection, limits, anchor_path).map_err(failure)?;
        let _ = self.journal.core.set(core);
        Ok(())
    }

    pub(in crate::storage) fn journal_active(&self) -> bool {
        self.journal_core().is_some()
    }

    pub(super) fn journal_core(&self) -> Option<&JournalCore> {
        if self.journal.recovered.load(Ordering::Acquire) {
            return None;
        }
        self.journal.core.get()
    }

    /// True once this store runs without a journal because the journal failed.
    pub(in crate::storage) fn in_recovery(&self) -> bool {
        self.journal.recovered.load(Ordering::Acquire)
    }

    /// Sync must never block capture. When the journal cannot be used (it refused to start, a
    /// write is unrepresentable or over quota, or it lost its footing) the observers are
    /// removed, the reason is recorded, and every write goes on as a plain transaction. The
    /// journal stays off for this database until it is repaired; the record survives restarts.
    pub(in crate::storage) fn enter_recovery(&self, reason: &str) {
        if self.journal.recovered.swap(true, Ordering::AcqRel) {
            return;
        }
        let Ok(mut connection) = self.connection.lock() else {
            return;
        };
        let _ = (|| -> rusqlite::Result<()> {
            let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let names: Vec<String> = {
                let mut q = tx.prepare(
                    "SELECT name FROM sqlite_master WHERE type='trigger' AND name LIKE 'sync_observe_%'",
                )?;
                let rows = q.query_map([], |r| r.get(0))?;
                rows.collect::<Result<_, _>>()?
            };
            for name in names {
                tx.execute_batch(&format!("DROP TRIGGER \"{name}\""))?;
            }
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS sync_recovery(id INTEGER PRIMARY KEY CHECK(id=1), reason TEXT NOT NULL, at TEXT NOT NULL)",
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO sync_recovery(id,reason,at) VALUES(1,?1,?2)",
                rusqlite::params![
                    reason,
                    crate::storage::capture_store::now_rfc3339().unwrap_or_default()
                ],
            )?;
            tx.commit()
        })();
    }

    /// Whether an earlier run recorded a recovery for this database.
    pub(in crate::storage) fn recovery_recorded(&self) -> bool {
        let Ok(connection) = self.connection.lock() else {
            return false;
        };
        let has_table = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name='sync_recovery'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .unwrap_or(false);
        has_table
            && connection
                .query_row("SELECT count(*) FROM sync_recovery", [], |r| {
                    r.get::<_, i64>(0)
                })
                .map(|n| n > 0)
                .unwrap_or(false)
    }

    /// Mark recovery without touching the database (the record already exists).
    pub(in crate::storage) fn resume_recovery(&self) {
        self.journal.recovered.store(true, Ordering::Release);
    }

    /// Run `work` as one atomic write. See the module comment.
    pub(in crate::storage) fn journaled_write<T, E>(
        &self,
        mut work: impl FnMut(&mut WriteScope<'_, '_>) -> Result<T, E>,
    ) -> Result<T, JournaledError<E>> {
        if let Some(core) = self.journal_core() {
            let mut domain_error = None;
            let result = core.run(&self.connection, |tx| {
                let mut scope = WriteScope {
                    tx: Some(tx),
                    conn: None,
                };
                work(&mut scope).map_err(|e| {
                    domain_error = Some(e);
                    JournalError::Domain
                })
            });
            match (result, domain_error) {
                (Ok(value), _) => return Ok(value),
                (Err(_), Some(e)) => return Err(JournaledError::Domain(e)),
                (Err(e), None) => match failure(e) {
                    // The journal, not the data, is the problem: stop journaling and retry
                    // this same write as a plain transaction (the failed attempt rolled back).
                    f @ (JournalFailure::Rejected | JournalFailure::Unavailable) => {
                        self.enter_recovery(&format!("write: {f:?}"));
                    }
                    f => return Err(JournaledError::Journal(f)),
                },
            }
        }
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| JournaledError::Journal(JournalFailure::Unavailable))?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(JournaledError::Database)?;
        let mut scope = WriteScope {
            tx: None,
            conn: Some(&tx),
        };
        match work(&mut scope) {
            Ok(value) => {
                tx.commit().map_err(JournaledError::Database)?;
                Ok(value)
            }
            Err(e) => Err(JournaledError::Domain(e)),
        }
    }
}
