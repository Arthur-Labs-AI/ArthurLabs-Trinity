//! What the app can truthfully say about sync today. The journal (the local change log that
//! sync will replicate) is on, or it failed and the app runs without it ("recovery"). Pairing
//! with another device is not available in this build, so those fields are fixed for now and
//! exist so the contract does not change shape when pairing arrives.
//!
//! Mirrors `SyncStatus` in `packages/contracts/api.ts`.
use crate::storage::capture_store::CaptureStore;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalState {
    /// Every write is being recorded.
    Active,
    /// The journal failed; capture and editing continue without it (see `choke::enter_recovery`).
    Recovery,
    /// No journal exists on this database (only before the schema upgrade).
    Off,
}

/// A coarse reason, never the internal error text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryReason {
    /// The journal could not start when the database was opened.
    StartFailed,
    /// The journal refused a write (data it cannot record, or a size limit).
    WriteRefused,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairingState {
    /// Pairing a second device is not available in this build or on this device.
    Unavailable,
    /// This device can add another one (sync is on and the change record is running).
    Available,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    /// The saved switch. OFF until a person turns it on; filled in by the command layer.
    pub enabled: bool,
    pub journal: JournalState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_reason: Option<RecoveryReason>,
    /// When the journal was turned off (RFC 3339); present only in recovery.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovered_at: Option<String>,
    pub pairing: PairingState,
    pub paired_devices: u32,
    /// Always `null` until a sync has happened.
    pub last_sync_at: Option<String>,
}

fn reason_of(text: &str) -> RecoveryReason {
    if text.starts_with("activation") {
        RecoveryReason::StartFailed
    } else if text.starts_with("write") || text.starts_with("adapter") {
        RecoveryReason::WriteRefused
    } else {
        RecoveryReason::Unknown
    }
}

impl CaptureStore {
    /// The journal origin this device writes its changes under, once the change record has been
    /// started. It is what a paired device is registered to, so its changes can be told apart.
    pub(crate) fn journal_origin(&self) -> Option<uuid::Uuid> {
        let c = self.connection.lock().ok()?;
        let text: String = c
            .query_row(
                "SELECT origin_id FROM sync_local WHERE singleton=1",
                [],
                |r| r.get(0),
            )
            .ok()?;
        uuid::Uuid::parse_str(&text).ok()
    }

    pub fn sync_status(&self) -> SyncStatus {
        let (journal, recovery_reason, recovered_at) = if self.in_recovery() {
            let recorded = self.connection.lock().ok().and_then(|c| {
                c.query_row(
                    "SELECT reason, at FROM sync_recovery WHERE id = 1",
                    [],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .ok()
            });
            match recorded {
                Some((reason, at)) => (JournalState::Recovery, Some(reason_of(&reason)), Some(at)),
                None => (JournalState::Recovery, Some(RecoveryReason::Unknown), None),
            }
        } else if self.journal_active() {
            (JournalState::Active, None, None)
        } else {
            (JournalState::Off, None, None)
        };
        SyncStatus {
            enabled: false,
            journal,
            recovery_reason,
            recovered_at,
            pairing: PairingState::Unavailable,
            paired_devices: 0,
            last_sync_at: None,
        }
    }
}
