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
use std::sync::OnceLock;

/// Holds the store's journal for the life of the process once it is activated.
#[derive(Default)]
pub(in crate::storage) struct JournalSlot(OnceLock<JournalCore>);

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
        if self.journal.0.get().is_some() {
            return Ok(());
        }
        let core = JournalCore::open(&self.connection, limits, anchor_path).map_err(failure)?;
        let _ = self.journal.0.set(core);
        Ok(())
    }

    pub(in crate::storage) fn journal_active(&self) -> bool {
        self.journal.0.get().is_some()
    }

    pub(super) fn journal_core(&self) -> Option<&JournalCore> {
        self.journal.0.get()
    }

    /// Run `work` as one atomic write. See the module comment.
    pub(in crate::storage) fn journaled_write<T, E>(
        &self,
        work: impl FnOnce(&mut WriteScope<'_, '_>) -> Result<T, E>,
    ) -> Result<T, JournaledError<E>> {
        if let Some(core) = self.journal.0.get() {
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
            return match (result, domain_error) {
                (Ok(value), _) => Ok(value),
                (Err(_), Some(e)) => Err(JournaledError::Domain(e)),
                (Err(e), None) => Err(JournaledError::Journal(failure(e))),
            };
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
