//! Sync now: one manual sync with one paired device, started by a click. Nothing here runs by itself.
//!
//! The session runs on its own thread (it is blocking); the screen polls [`SyncService::status`]. It
//! dials the paired device at its last known address, so both apps must be open on the same network.
//! The result says how many new items arrived here and whether anything needs attention (for example a
//! conflict that was kept as a branch). Needs the sync switch ON.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Idle,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunFailure {
    SyncOff,
    NotPaired,
    NoAddress,
    /// Nothing answered, or the link dropped.
    Unreachable,
    /// The device that answered is not that paired device.
    NotTrusted,
    /// Too much to move in one go; run it again.
    TooLarge,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRunView {
    pub state: RunState,
    /// Only with `state: "failed"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<RunFailure>,
    /// New items that arrived on this device; only with `state: "done"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub received: Option<u64>,
    /// Items this device offered to the other one; only with `state: "done"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent: Option<u64>,
    /// Something needs a look (for example a conflict kept as a branch); only with `state: "done"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs_attention: Option<bool>,
}
impl SyncRunView {
    const IDLE: Self = Self {
        state: RunState::Idle,
        reason: None,
        received: None,
        sent: None,
        needs_attention: None,
    };
    const RUNNING: Self = Self {
        state: RunState::Running,
        reason: None,
        received: None,
        sent: None,
        needs_attention: None,
    };
    fn failed(reason: RunFailure) -> Self {
        Self {
            state: RunState::Failed,
            reason: Some(reason),
            received: None,
            sent: None,
            needs_attention: None,
        }
    }
    fn done(received: u64, sent: u64, needs_attention: bool) -> Self {
        Self {
            state: RunState::Done,
            reason: None,
            received: Some(received),
            sent: Some(sent),
            needs_attention: Some(needs_attention),
        }
    }
}

#[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
mod imp {
    use super::*;
    use crate::runtime::RuntimeHandle;
    use crate::storage::enrollment_store::group_members;
    use crate::storage::pairing_ceremony::fingerprint;
    use crate::storage::pairing_endpoint::local_network;
    use crate::storage::peer_link::{sync_with, LINK_PORT};
    use crate::storage::sync_store::{applied_count, sent_count, CandidateSyncStore};
    use crate::sync_api::Error;
    use crate::sync_peers::{key_of, now_rfc3339, PeerBook};
    use std::net::SocketAddr;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub struct SyncService {
        view: Arc<Mutex<Option<SyncRunView>>>,
    }

    fn why(error: Error) -> RunFailure {
        match error {
            Error::Trust => RunFailure::NotTrusted,
            Error::Disconnected => RunFailure::Unreachable,
            Error::Limit | Error::StorageLimited | Error::SnapshotTooLarge => RunFailure::TooLarge,
            _ => RunFailure::Other,
        }
    }

    impl SyncService {
        /// Starts a sync with the paired device `fingerprint_text` on `port`; returns at once.
        pub fn start(
            &self,
            runtime: RuntimeHandle,
            peers: Arc<PeerBook>,
            sync_enabled: bool,
            fingerprint_text: &str,
            port: u16,
        ) -> SyncRunView {
            let Ok(mut view) = self.view.lock() else {
                return SyncRunView::failed(RunFailure::Other);
            };
            if view.is_some_and(|v| v.state == RunState::Running) {
                return SyncRunView::RUNNING;
            }
            let refuse = |view: &mut Option<SyncRunView>, reason| {
                let failed = SyncRunView::failed(reason);
                *view = Some(failed);
                failed
            };
            if !sync_enabled {
                return refuse(&mut view, RunFailure::SyncOff);
            }
            let wanted = key_of(fingerprint_text);
            let Some(target) = group_members(runtime.store()).ok().and_then(|members| {
                members
                    .into_iter()
                    .find(|m| !m.local && key_of(&fingerprint(&m.key)) == wanted)
            }) else {
                return refuse(&mut view, RunFailure::NotPaired);
            };
            let Some(address) = peers
                .get(&wanted)
                .and_then(|p| p.address)
                .filter(|ip| local_network(*ip))
            else {
                return refuse(&mut view, RunFailure::NoAddress);
            };
            *view = Some(SyncRunView::RUNNING);
            let shared = self.view.clone();
            let spawned = std::thread::Builder::new()
                .name("arthur-sync-now".into())
                .spawn(move || {
                    let outcome = (|| {
                        let store = CandidateSyncStore::production(runtime.store())?;
                        let before = applied_count(runtime.store());
                        let offered = sent_count(runtime.store());
                        let report = sync_with(
                            &runtime,
                            &store,
                            &target.key,
                            SocketAddr::new(address, port),
                        )?;
                        let received = applied_count(runtime.store()).saturating_sub(before);
                        let sent = sent_count(runtime.store()).saturating_sub(offered);
                        Ok::<_, Error>((received, sent, report.needs_attention))
                    })();
                    let finished = match outcome {
                        Ok((received, sent, attention)) => {
                            peers.record_synced(&wanted, &now_rfc3339());
                            SyncRunView::done(received, sent, attention)
                        }
                        Err(error) => SyncRunView::failed(why(error)),
                    };
                    if let Ok(mut view) = shared.lock() {
                        *view = Some(finished);
                    }
                });
            if spawned.is_err() {
                return refuse(&mut view, RunFailure::Other);
            }
            SyncRunView::RUNNING
        }

        pub fn status(&self) -> SyncRunView {
            self.view
                .lock()
                .ok()
                .and_then(|v| *v)
                .unwrap_or(SyncRunView::IDLE)
        }

        /// Clears a finished result (a running sync is left to finish).
        pub fn clear(&self) -> SyncRunView {
            if let Ok(mut view) = self.view.lock() {
                if view.is_some_and(|v| v.state != RunState::Running) {
                    *view = None;
                }
            }
            self.status()
        }
    }

    pub const PORT: u16 = LINK_PORT;
}

#[cfg(not(any(windows, target_os = "android", target_os = "macos", target_os = "ios")))]
mod imp {
    use super::*;
    use crate::runtime::RuntimeHandle;
    use crate::sync_peers::PeerBook;
    use std::sync::Arc;

    #[derive(Default)]
    pub struct SyncService;
    impl SyncService {
        pub fn start(
            &self,
            _: RuntimeHandle,
            _: Arc<PeerBook>,
            _: bool,
            _: &str,
            _: u16,
        ) -> SyncRunView {
            SyncRunView::failed(RunFailure::Other)
        }
        pub fn status(&self) -> SyncRunView {
            SyncRunView::IDLE
        }
        pub fn clear(&self) -> SyncRunView {
            SyncRunView::IDLE
        }
    }
    pub const PORT: u16 = 0;
}

pub use imp::SyncService;

use crate::runtime::RuntimeHandle;
use crate::sync_peers::PeerBook;
use crate::sync_settings::SyncSettings;
use std::sync::Arc;
use tauri::State;

/// Starts one sync with a paired device. Returns at once; the screen polls [`get_sync_run`].
#[tauri::command]
pub fn start_sync(
    runtime: State<'_, RuntimeHandle>,
    peers: State<'_, Arc<PeerBook>>,
    settings: State<'_, Arc<SyncSettings>>,
    service: State<'_, SyncService>,
    fingerprint: String,
) -> SyncRunView {
    service.start(
        runtime.inner().clone(),
        peers.inner().clone(),
        settings.enabled(),
        &fingerprint,
        imp::PORT,
    )
}

#[tauri::command]
pub fn get_sync_run(service: State<'_, SyncService>) -> SyncRunView {
    service.status()
}

/// Clears the result of a finished sync.
#[tauri::command]
pub fn clear_sync_run(service: State<'_, SyncService>) -> SyncRunView {
    service.clear()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_serializes_to_the_contract_shape() {
        assert_eq!(
            serde_json::to_value(SyncRunView::IDLE).unwrap(),
            serde_json::json!({ "state": "idle" })
        );
        assert_eq!(
            serde_json::to_value(SyncRunView::done(3, 2, false)).unwrap(),
            serde_json::json!({ "state": "done", "received": 3, "sent": 2, "needsAttention": false })
        );
        assert_eq!(
            serde_json::to_value(SyncRunView::failed(RunFailure::NotTrusted)).unwrap(),
            serde_json::json!({ "state": "failed", "reason": "not_trusted" })
        );
    }
}
