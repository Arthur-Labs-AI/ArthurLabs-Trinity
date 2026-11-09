use tauri::State;

use crate::runtime::RuntimeHandle;
use crate::storage::journal::SyncStatus;

/// Read-only: reports whether the local change log is on and whether pairing is available.
/// It starts no network activity and changes nothing.
#[tauri::command]
pub fn get_sync_status(store: State<'_, RuntimeHandle>) -> SyncStatus {
    store.sync_status()
}

#[cfg(test)]
mod tests {
    use crate::storage::capture_store::CaptureStore;

    #[test]
    fn serializes_to_the_contract_shape() {
        let store = CaptureStore::open_in_memory().unwrap();
        let value = serde_json::to_value(store.sync_status()).unwrap();
        let object = value.as_object().unwrap();
        // Optional recovery fields are absent (not null) while the journal is active.
        let mut keys: Vec<_> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["journal", "lastSyncAt", "pairedDevices", "pairing"]);
        assert_eq!(object["journal"], "active");
        assert_eq!(object["pairing"], "unavailable");
        assert_eq!(object["pairedDevices"], 0);
        assert!(object["lastSyncAt"].is_null());
    }
}
