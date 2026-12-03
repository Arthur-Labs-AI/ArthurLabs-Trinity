use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::runtime::RuntimeHandle;
use crate::storage::capture_store::CaptureStore;
use crate::storage::journal::{JournalState, PairingState, SyncStatus};
use crate::sync_settings::SyncSettings;

/// Why a sync setting could not be changed. The native layer rejects with `{ code, message }`;
/// `message` is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncError {
    pub code: &'static str,
    pub message: &'static str,
}

impl SyncError {
    /// The change record is not running, so there is nothing for sync to build on.
    const JOURNAL_UNAVAILABLE: Self = Self {
        code: "journal_unavailable",
        message:
            "Arthur is not keeping its change record on this device, so this cannot be turned on.",
    };
    const NOT_SAVED: Self = Self {
        code: "not_saved",
        message: "The setting could not be saved.",
    };
}

/// What the app can say now: the journal's state plus the saved switch.
pub fn status(store: &CaptureStore, settings: &SyncSettings) -> SyncStatus {
    let base = store.sync_status();
    let can_pair = cfg!(any(
        windows,
        target_os = "android",
        target_os = "macos",
        target_os = "ios"
    )) && settings.enabled()
        && base.journal == JournalState::Active;
    SyncStatus {
        enabled: settings.enabled(),
        pairing: if can_pair {
            PairingState::Available
        } else {
            PairingState::Unavailable
        },
        paired_devices: paired_devices(store),
        ..base
    }
}

#[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
fn paired_devices(store: &CaptureStore) -> u32 {
    crate::storage::enrollment_store::paired_devices(store)
}
#[cfg(not(any(windows, target_os = "android", target_os = "macos", target_os = "ios")))]
fn paired_devices(_: &CaptureStore) -> u32 {
    0
}

/// Turning sync ON needs the change record to be running; turning it OFF always works. This stores
/// the choice only: it starts no network activity and pairs nothing.
pub fn set_enabled(
    store: &CaptureStore,
    settings: &SyncSettings,
    enabled: bool,
) -> Result<SyncStatus, SyncError> {
    if enabled && store.sync_status().journal != JournalState::Active {
        return Err(SyncError::JOURNAL_UNAVAILABLE);
    }
    settings.set(enabled).map_err(|_| SyncError::NOT_SAVED)?;
    Ok(status(store, settings))
}

/// Read-only: reports whether sync is switched on, whether the local change log is on and whether
/// pairing is available. It starts no network activity and changes nothing.
#[tauri::command]
pub fn get_sync_status(
    store: State<'_, RuntimeHandle>,
    settings: State<'_, Arc<SyncSettings>>,
    peers: State<'_, Arc<crate::sync_peers::PeerBook>>,
    link: State<'_, crate::commands::link::LinkService>,
) -> SyncStatus {
    // The listener for paired devices follows the saved switch and the group.
    crate::commands::link::reconcile(&link, &store, &peers, &settings);
    SyncStatus {
        last_sync_at: peers.last_synced(),
        ..status(&store, &settings)
    }
}

#[tauri::command]
pub fn set_sync_enabled(
    store: State<'_, RuntimeHandle>,
    settings: State<'_, Arc<SyncSettings>>,
    peers: State<'_, Arc<crate::sync_peers::PeerBook>>,
    link: State<'_, crate::commands::link::LinkService>,
    enabled: bool,
) -> Result<SyncStatus, SyncError> {
    let saved = set_enabled(&store, &settings, enabled)?;
    crate::commands::link::reconcile(&link, &store, &peers, &settings);
    Ok(SyncStatus {
        last_sync_at: peers.last_synced(),
        ..saved
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::capture_store::CaptureStore;

    #[test]
    fn serializes_to_the_contract_shape() {
        let store = CaptureStore::open_in_memory().unwrap();
        let value = serde_json::to_value(status(&store, &SyncSettings::in_memory(false))).unwrap();
        let object = value.as_object().unwrap();
        // Optional recovery fields are absent (not null) while the journal is active.
        let mut keys: Vec<_> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "enabled",
                "journal",
                "lastSyncAt",
                "pairedDevices",
                "pairing"
            ]
        );
        assert_eq!(object["enabled"], false);
        assert_eq!(object["journal"], "active");
        assert_eq!(object["pairing"], "unavailable");
        assert_eq!(object["pairedDevices"], 0);
        assert!(object["lastSyncAt"].is_null());
    }

    #[test]
    fn the_error_serializes_as_code_and_message() {
        let value = serde_json::to_value(SyncError::JOURNAL_UNAVAILABLE).unwrap();
        assert_eq!(value["code"], "journal_unavailable");
        assert!(value["message"].as_str().is_some_and(|m| !m.is_empty()));
    }

    #[test]
    fn it_can_be_turned_on_and_off_while_the_journal_runs_and_the_status_follows() {
        let store = CaptureStore::open_in_memory().unwrap();
        let settings = SyncSettings::in_memory(false);
        assert!(!status(&store, &settings).enabled);
        assert!(set_enabled(&store, &settings, true).unwrap().enabled);
        assert!(status(&store, &settings).enabled);
        // Idempotent.
        assert!(set_enabled(&store, &settings, true).unwrap().enabled);
        assert!(!set_enabled(&store, &settings, false).unwrap().enabled);
    }

    #[test]
    fn it_cannot_be_turned_on_without_the_journal_but_can_always_be_turned_off() {
        // No journal schema at all.
        let off = CaptureStore::open_v9_in_memory().unwrap();
        let settings = SyncSettings::in_memory(false);
        assert_eq!(
            set_enabled(&off, &settings, true),
            Err(SyncError::JOURNAL_UNAVAILABLE)
        );
        assert!(!settings.enabled());
        // A journal that failed.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("arthur.db");
        {
            let v9 = CaptureStore::open_v9(&path).unwrap();
            v9.execute_sql_for_test(&format!(
                "INSERT INTO captures(id,source,content,created_at,project_id) VALUES('not-a-uuid','text','legacy','2026-01-01T00:00:00Z','{}')",
                crate::storage::migrations::INBOX_PROJECT_ID
            ));
        }
        let recovered = CaptureStore::open(&path).unwrap();
        assert_eq!(
            set_enabled(&recovered, &settings, true),
            Err(SyncError::JOURNAL_UNAVAILABLE)
        );
        // It was on before the journal failed: turning it off still works.
        let was_on = SyncSettings::in_memory(true);
        assert!(!set_enabled(&recovered, &was_on, false).unwrap().enabled);
    }

    #[test]
    fn a_failed_save_is_reported_and_leaves_the_switch_alone() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let settings = SyncSettings::new(blocker.join("settings.json"));
        let store = CaptureStore::open_in_memory().unwrap();
        assert_eq!(
            set_enabled(&store, &settings, true),
            Err(SyncError::NOT_SAVED)
        );
        assert!(!status(&store, &settings).enabled);
    }
}
