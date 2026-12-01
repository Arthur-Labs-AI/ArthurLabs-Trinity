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

/// A device this one removed and can reconnect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedDeviceView {
    pub fingerprint: String,
    /// The name the device gave itself, if this device was told it. Untrusted text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevicesView {
    pub listening: ListenState,
    pub devices: Vec<PairedDeviceView>,
    /// Devices removed on this one, in a steady order; absent when there are none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<RemovedDeviceView>,
    /// Received items this device keeps, and how many it can keep in all.
    pub received_used: u64,
    pub received_limit: u64,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddressProblem {
    /// Not a private network address (such as 192.168.1.20).
    InvalidAddress,
    /// That fingerprint is not a paired device of this group.
    NotPaired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressSavedView {
    pub saved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<AddressProblem>,
}
impl AddressSavedView {
    fn refused(reason: AddressProblem) -> Self {
        Self {
            saved: false,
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

#[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
mod imp {
    use super::*;
    use crate::runtime::RuntimeHandle;
    use crate::storage::enrollment_store::{disconnected_members, group_members};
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
        // This device's own address on the local network, so a person can read it here and type it
        // on the other device.
        let own = crate::commands::pairing::local_addresses()
            .first()
            .map(|ip| ip.to_string());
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
                    address: if member.local {
                        own.clone()
                    } else {
                        known.and_then(|p| p.address).map(|ip| ip.to_string())
                    },
                }
            })
            .collect();
        // This device first, then the others in a steady order.
        devices.sort_by(|a, b| {
            b.this_device
                .cmp(&a.this_device)
                .then_with(|| a.fingerprint.cmp(&b.fingerprint))
        });
        let mut removed: Vec<RemovedDeviceView> = disconnected_members(runtime.store())
            .unwrap_or_default()
            .into_iter()
            .map(|member| {
                let print = fingerprint(&member.key);
                RemovedDeviceView {
                    name: peers.get(&print).and_then(|p| p.name),
                    fingerprint: print,
                }
            })
            .collect();
        removed.sort_by(|a, b| a.fingerprint.cmp(&b.fingerprint));
        PairedDevicesView {
            listening,
            devices,
            removed,
            received_used: crate::storage::sync_store::received_count(runtime.store()),
            received_limit: crate::storage::sync_store::RECEIVE_LIMIT,
        }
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

    /// Saves the address a person typed for a paired device. Only a private network address of a
    /// device that is in this group is kept.
    pub fn set_address(
        runtime: &RuntimeHandle,
        peers: &PeerBook,
        fingerprint_text: &str,
        address: &str,
    ) -> AddressSavedView {
        let wanted = crate::sync_peers::key_of(fingerprint_text);
        let paired = group_members(runtime.store()).is_ok_and(|members| {
            members
                .iter()
                .any(|m| !m.local && crate::sync_peers::key_of(&fingerprint(&m.key)) == wanted)
        });
        if !paired {
            return AddressSavedView::refused(AddressProblem::NotPaired);
        }
        match address.trim().parse::<std::net::IpAddr>() {
            Ok(ip)
                if crate::storage::pairing_endpoint::local_network(ip)
                    && !ip.is_unspecified()
                    && !ip.is_multicast() =>
            {
                peers.record(&wanted, None, Some(ip));
                AddressSavedView {
                    saved: true,
                    reason: None,
                }
            }
            _ => AddressSavedView::refused(AddressProblem::InvalidAddress),
        }
    }

    pub const PORT: u16 = LINK_PORT;
}

#[cfg(not(any(windows, target_os = "android", target_os = "macos", target_os = "ios")))]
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
            removed: Vec::new(),
            received_used: 0,
            received_limit: 0,
        }
    }
    pub async fn test(_: RuntimeHandle, _: Arc<PeerBook>, _: String, _: u16) -> ConnectionTestView {
        ConnectionTestView::failed(TestReason::Other)
    }
    pub fn set_address(_: &RuntimeHandle, _: &PeerBook, _: &str, _: &str) -> AddressSavedView {
        AddressSavedView::refused(AddressProblem::NotPaired)
    }
    pub const PORT: u16 = 0;
}

pub use imp::{list as devices, set_address, LinkService};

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

/// Saves the address a person typed for a paired device (the phone and the laptop can each be told
/// where the other is). Changes nothing else.
#[tauri::command]
pub fn set_peer_address(
    runtime: State<'_, RuntimeHandle>,
    peers: State<'_, Arc<PeerBook>>,
    fingerprint: String,
    address: String,
) -> AddressSavedView {
    set_address(&runtime, &peers, &fingerprint, &address)
}

/// Disconnects a peer on this device. Received content and signed history are retained.
#[tauri::command]
pub fn remove_paired_device(
    runtime: State<'_, RuntimeHandle>,
    peers: State<'_, Arc<PeerBook>>,
    settings: State<'_, Arc<SyncSettings>>,
    service: State<'_, LinkService>,
    fingerprint: String,
) -> Result<(), String> {
    #[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
    {
        crate::storage::enrollment_store::disconnect_peer(runtime.store(), &fingerprint)
            .map_err(|_| "Could not remove the device. Try again.".to_string())?;
        reconcile(&service, &runtime, &peers, &settings);
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "android", target_os = "macos", target_os = "ios")))]
    {
        let _ = (runtime, peers, settings, service, fingerprint);
        Err("Could not remove the device. Try again.".into())
    }
}

/// Undoes `remove_paired_device`: sync with that device may resume. The device must be one this
/// device removed; nothing new is trusted.
#[tauri::command]
pub fn reconnect_paired_device(
    runtime: State<'_, RuntimeHandle>,
    peers: State<'_, Arc<PeerBook>>,
    settings: State<'_, Arc<SyncSettings>>,
    service: State<'_, LinkService>,
    fingerprint: String,
) -> Result<(), String> {
    #[cfg(any(windows, target_os = "android", target_os = "macos", target_os = "ios"))]
    {
        crate::storage::enrollment_store::reconnect_peer(runtime.store(), &fingerprint)
            .map_err(|_| "Could not reconnect the device. Try again.".to_string())?;
        reconcile(&service, &runtime, &peers, &settings);
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "android", target_os = "macos", target_os = "ios")))]
    {
        let _ = (runtime, peers, settings, service, fingerprint);
        Err("Could not reconnect the device. Try again.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_answer_serializes_to_the_contract_shape() {
        assert_eq!(
            serde_json::to_value(AddressSavedView {
                saved: true,
                reason: None
            })
            .unwrap(),
            serde_json::json!({ "saved": true })
        );
        assert_eq!(
            serde_json::to_value(AddressSavedView::refused(AddressProblem::InvalidAddress))
                .unwrap(),
            serde_json::json!({ "saved": false, "reason": "invalid_address" })
        );
    }

    #[test]
    fn removed_devices_serialize_only_when_there_are_some() {
        let list = serde_json::to_value(PairedDevicesView {
            received_used: 0,
            received_limit: 2000,
            listening: ListenState::Off,
            devices: Vec::new(),
            removed: vec![
                RemovedDeviceView {
                    fingerprint: "1111 2222 3333 4444".into(),
                    name: Some("Pixel phone".into()),
                },
                RemovedDeviceView {
                    fingerprint: "5555 6666 7777 8888".into(),
                    name: None,
                },
            ],
        })
        .unwrap();
        assert_eq!(
            list["removed"],
            serde_json::json!([
                { "fingerprint": "1111 2222 3333 4444", "name": "Pixel phone" },
                { "fingerprint": "5555 6666 7777 8888" }
            ])
        );
    }

    #[test]
    fn the_views_serialize_to_the_contract_shape() {
        let list = serde_json::to_value(PairedDevicesView {
            received_used: 12,
            received_limit: 2000,
            listening: ListenState::On,
            removed: Vec::new(),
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
                "receivedUsed": 12,
                "receivedLimit": 2000,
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
