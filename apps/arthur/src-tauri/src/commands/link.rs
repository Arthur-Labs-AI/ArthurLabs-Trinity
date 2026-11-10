//! Paired devices: the list people read, the listener that runs only while sync is ON and this
//! device belongs to a group, and the connection test.
//!
//! The list shows what the signed registry says (a fingerprint of each device's key, this device
//! included) plus what this device remembers for reading: the name a device gave itself and where it
//! was last seen. The test starts nothing by itself and moves no user data.
use crate::commands::pairing::PairedPeer;
use crate::sync_peers::PeerBook;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ListenState {
    /// Not listening: sync is off, or this device is in no group.
    Off,
    On,
    /// It should be listening but could not start (for example the port is busy).
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDeviceView {
    /// Sixteen hex digits of the key's device id, in groups of four.
    pub fingerprint: String,
    /// The name the device gave itself, if this device was told it. Untrusted text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// This device itself.
    pub this_device: bool,
    /// Where the device was last seen on the network.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevicesView {
    pub listening: ListenState,
    pub devices: Vec<PairedDeviceView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TestReason {
    SyncOff,
    NoAddress,
    Unreachable,
    NotTrusted,
    Timeout,
    NotPaired,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TestOutcome {
    Ok,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestView {
    pub result: TestOutcome,
    /// How long the round trip took; only with `result: "ok"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub millis: Option<u64>,
    /// Only with `result: "failed"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<TestReason>,
}
impl ConnectionTestView {
    fn failed(reason: TestReason) -> Self {
        Self {
            result: TestOutcome::Failed,
            millis: None,
            reason: Some(reason),
        }
    }
}

/// Remembers a device that was just paired with. Cosmetic: it never decides who is trusted.
pub fn remember(peers: &PeerBook, paired: Option<PairedPeer>) {
    if let Some(peer) = paired {
        peers.record(&peer.fingerprint, peer.name.as_deref(), peer.address);
    }
}

#[cfg(any(windows, target_os = "android"))]
mod imp {
    use super::*;
    use crate::runtime::RuntimeHandle;
    use crate::storage::enrollment_store::group_members;
    use crate::storage::pairing_ceremony::fingerprint;
    use crate::storage::peer_link::{self, LinkHost, TestFailure, TestResult, LINK_PORT};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub struct LinkService {
        host: Mutex<Option<LinkHost>>,
        failed: AtomicBool,
    }

    impl LinkService {
        /// Starts or stops the listener so it matches `wanted`. Safe to call as often as needed.
        pub fn reconcile(
            &self,
            runtime: &RuntimeHandle,
            peers: &Arc<PeerBook>,
            wanted: bool,
            port: u16,
        ) {
            let Ok(mut host) = self.host.lock() else {
                return;
            };
            match (wanted, host.is_some()) {
                (true, false) => match LinkHost::start(runtime.clone(), peers.clone(), port) {
                    Ok(started) => {
                        self.failed.store(false, Ordering::SeqCst);
                        *host = Some(started);
                    }
                    Err(_) => self.failed.store(true, Ordering::SeqCst),
                },
                (false, true) => {
                    *host = None;
                    self.failed.store(false, Ordering::SeqCst);
                }
                (false, false) => self.failed.store(false, Ordering::SeqCst),
                (true, true) => {}
            }
        }

        pub fn state(&self) -> ListenState {
            let running = self.host.lock().map(|h| h.is_some()).unwrap_or(false);
            if running {
                ListenState::On
            } else if self.failed.load(Ordering::SeqCst) {
                ListenState::Unavailable
            } else {
                ListenState::Off
            }
        }

        /// The port the listener is on, when it is running.
        #[cfg(test)]
        pub fn port(&self) -> Option<u16> {
            self.host.lock().ok()?.as_ref().map(|h| h.port())
        }
    }

    pub fn list(
        runtime: &RuntimeHandle,
        peers: &PeerBook,
        listening: ListenState,
    ) -> PairedDevicesView {
        let mut devices: Vec<PairedDeviceView> = group_members(runtime.store())
            .unwrap_or_default()
            .into_iter()
            .map(|member| {
                let print = fingerprint(&member.key);
                let known = if member.local {
                    None
                } else {
                    peers.get(&print)
                };
                PairedDeviceView {
                    fingerprint: print,
                    name: known.as_ref().and_then(|p| p.name.clone()),
                    this_device: member.local,
                    address: known.and_then(|p| p.address).map(|ip| ip.to_string()),
                }
            })
            .collect();
        // This device first, then the others in a steady order.
        devices.sort_by(|a, b| {
            b.this_device
                .cmp(&a.this_device)
                .then_with(|| a.fingerprint.cmp(&b.fingerprint))
        });
        PairedDevicesView { listening, devices }
    }

    /// Runs the test on its own thread so no caller waits on a socket.
    pub async fn test(
        runtime: RuntimeHandle,
        peers: Arc<PeerBook>,
        fingerprint_text: String,
        port: u16,
    ) -> ConnectionTestView {
        let (send, receive) = tokio::sync::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("arthur-link-test".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map(|rt| {
                        rt.block_on(peer_link::test(&runtime, &peers, &fingerprint_text, port))
                    })
                    .unwrap_or(TestResult::Failed(TestFailure::Other));
                let _ = send.send(result);
            });
        if spawned.is_err() {
            return ConnectionTestView::failed(TestReason::Other);
        }
        match receive.await {
            Ok(TestResult::Ok { millis }) => ConnectionTestView {
                result: TestOutcome::Ok,
                millis: Some(millis),
                reason: None,
            },
            Ok(TestResult::Failed(failure)) => ConnectionTestView::failed(match failure {
                TestFailure::NoAddress => TestReason::NoAddress,
                TestFailure::Unreachable => TestReason::Unreachable,
                TestFailure::NotTrusted => TestReason::NotTrusted,
                TestFailure::Timeout => TestReason::Timeout,
                TestFailure::NotPaired => TestReason::NotPaired,
                TestFailure::Other => TestReason::Other,
            }),
            Err(_) => ConnectionTestView::failed(TestReason::Other),
        }
    }

    pub const PORT: u16 = LINK_PORT;
}

#[cfg(not(any(windows, target_os = "android")))]
mod imp {
    use super::*;
    use crate::runtime::RuntimeHandle;
    use std::sync::Arc;

    #[derive(Default)]
    pub struct LinkService;
    impl LinkService {
        pub fn reconcile(&self, _: &RuntimeHandle, _: &Arc<PeerBook>, _: bool, _: u16) {}
        pub fn state(&self) -> ListenState {
            ListenState::Off
        }
    }
    pub fn list(_: &RuntimeHandle, _: &PeerBook, listening: ListenState) -> PairedDevicesView {
        PairedDevicesView {
            listening,
            devices: Vec::new(),
        }
    }
    pub async fn test(_: RuntimeHandle, _: Arc<PeerBook>, _: String, _: u16) -> ConnectionTestView {
        ConnectionTestView::failed(TestReason::Other)
    }
    pub const PORT: u16 = 0;
}

pub use imp::{list as devices, LinkService};

use crate::runtime::RuntimeHandle;
use crate::sync_settings::SyncSettings;
use std::sync::Arc;
use tauri::State;

/// Whether this device should be listening for its paired devices: sync is ON, the change record is
/// running and the device belongs to a group.
pub fn wanted(runtime: &RuntimeHandle, settings: &SyncSettings) -> bool {
    let status = crate::commands::sync::status(runtime.store(), settings);
    settings.enabled()
        && status.journal == crate::storage::journal::JournalState::Active
        && status.paired_devices > 0
}

/// Starts or stops the listener to match the saved switch and the group.
pub fn reconcile(
    service: &LinkService,
    runtime: &RuntimeHandle,
    peers: &Arc<PeerBook>,
    settings: &SyncSettings,
) {
    service.reconcile(runtime, peers, wanted(runtime, settings), imp::PORT);
}

/// The paired devices, this one first, with their fingerprints.
#[tauri::command]
pub fn list_paired_devices(
    runtime: State<'_, RuntimeHandle>,
    peers: State<'_, Arc<PeerBook>>,
    settings: State<'_, Arc<SyncSettings>>,
    pairing: State<'_, crate::commands::pairing::PairingService>,
    joining: State<'_, crate::commands::pairing::JoinService>,
    service: State<'_, LinkService>,
) -> PairedDevicesView {
    remember(&peers, pairing.take_paired());
    remember(&peers, joining.take_paired());
    reconcile(&service, &runtime, &peers, &settings);
    devices(&runtime, &peers, service.state())
}

/// Connects to one paired device and checks that it answers as that device. Starts only on a click.
#[tauri::command]
pub async fn test_connection(
    runtime: State<'_, RuntimeHandle>,
    peers: State<'_, Arc<PeerBook>>,
    settings: State<'_, Arc<SyncSettings>>,
    fingerprint: String,
) -> Result<ConnectionTestView, ()> {
    if !settings.enabled() {
        return Ok(ConnectionTestView::failed(TestReason::SyncOff));
    }
    let (runtime, peers) = (runtime.inner().clone(), peers.inner().clone());
    Ok(imp::test(runtime, peers, fingerprint, imp::PORT).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_views_serialize_to_the_contract_shape() {
        let list = serde_json::to_value(PairedDevicesView {
            listening: ListenState::On,
            devices: vec![
                PairedDeviceView {
                    fingerprint: "ab12 cd34 ef56 7890".into(),
                    name: None,
                    this_device: true,
                    address: None,
                },
                PairedDeviceView {
                    fingerprint: "1111 2222 3333 4444".into(),
                    name: Some("Pixel phone".into()),
                    this_device: false,
                    address: Some("192.168.1.7".into()),
                },
            ],
        })
        .unwrap();
        assert_eq!(
            list,
            serde_json::json!({
                "listening": "on",
                "devices": [
                    { "fingerprint": "ab12 cd34 ef56 7890", "thisDevice": true },
                    { "fingerprint": "1111 2222 3333 4444", "name": "Pixel phone", "thisDevice": false, "address": "192.168.1.7" }
                ]
            })
        );
        let ok = serde_json::to_value(ConnectionTestView {
            result: TestOutcome::Ok,
            millis: Some(12),
            reason: None,
        })
        .unwrap();
        assert_eq!(ok, serde_json::json!({ "result": "ok", "millis": 12 }));
        let failed =
            serde_json::to_value(ConnectionTestView::failed(TestReason::NotTrusted)).unwrap();
        assert_eq!(
            failed,
            serde_json::json!({ "result": "failed", "reason": "not_trusted" })
        );
    }
}
