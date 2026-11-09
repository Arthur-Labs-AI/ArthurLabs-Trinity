//! Adding a device from this one: start an invitation, see its code and countdown, approve or refuse
//! the device that asks, cancel. Everything here is started by a person; nothing runs by itself, and
//! it needs the sync switch ON.
//!
//! The service owns at most one invitation. The screen polls [`PairingService::status`]; the code is
//! shown only while the invitation is live, and the device's own name is shown as untrusted text next
//! to a fingerprint of its key.
use serde::Serialize;

/// Why an action could not be done. `message` is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PairingError {
    pub code: &'static str,
    pub message: &'static str,
}
impl PairingError {
    const SYNC_OFF: Self = Self {
        code: "sync_off",
        message: "Turn on \"Prepare this device for sync\" first.",
    };
    const NO_ADDRESS: Self = Self {
        code: "no_address",
        message: "This computer is not on a local network, so another device cannot reach it.",
    };
    const ALREADY_RUNNING: Self = Self {
        code: "already_running",
        message: "A device is already being added. Cancel it first to start a new code.",
    };
    const NOT_ADMIN: Self = Self {
        code: "not_admin",
        message: "Only the device that started this group of devices can add another one.",
    };
    const NOTHING_TO_APPROVE: Self = Self {
        code: "nothing_to_approve",
        message: "No device is waiting for approval.",
    };
    const FAILED: Self = Self {
        code: "failed",
        message: "Adding a device could not be started.",
    };
    #[cfg(not(any(windows, target_os = "android")))]
    const UNAVAILABLE: Self = Self {
        code: "unavailable",
        message: "Adding a device is not available on this system.",
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairingPhase {
    /// Nothing started.
    Idle,
    /// The code is showing and no device has connected yet.
    Waiting,
    /// A device proved it holds the code and a person must approve or refuse it.
    Approval,
    Paired,
    Rejected,
    Expired,
    Cancelled,
    /// Too many wrong attempts, or it could not go on.
    Closed,
}

/// The device that is asking. `name` is whatever that device calls itself: untrusted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingView {
    pub name: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingView {
    pub state: PairingPhase,
    /// The invitation to type or scan on the new device. Only while it is live.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds_left: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<PendingView>,
}
impl PairingView {
    fn idle() -> Self {
        Self {
            state: PairingPhase::Idle,
            code: None,
            seconds_left: None,
            pending: None,
        }
    }
}

#[cfg(any(windows, target_os = "android"))]
mod imp {
    use super::*;
    use crate::async_util::BoxFuture;
    use crate::runtime::RuntimeHandle;
    use crate::storage::pairing_ceremony::{Approver, PendingDevice};
    use crate::storage::pairing_endpoint::{HostOutcome, PairingHost};
    use crate::sync_api::security::SecurityError;
    use std::net::IpAddr;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tokio::sync::oneshot;

    /// What the person sees and the way their answer gets back to the ceremony.
    #[derive(Default)]
    struct Shared {
        pending: Mutex<Option<PendingView>>,
        answer: Mutex<Option<oneshot::Sender<bool>>>,
    }
    struct Screen(Arc<Shared>);
    impl Approver for Screen {
        fn decide<'a>(&'a self, device: PendingDevice) -> BoxFuture<'a, bool> {
            let shared = self.0.clone();
            Box::pin(async move {
                let (send, receive) = oneshot::channel();
                if let (Ok(mut pending), Ok(mut answer)) =
                    (shared.pending.lock(), shared.answer.lock())
                {
                    *pending = Some(PendingView {
                        name: device.name,
                        fingerprint: device.fingerprint,
                    });
                    *answer = Some(send);
                }
                // A cancelled or expired invitation drops this future; a closed channel is "no".
                let approved = receive.await.unwrap_or(false);
                if let Ok(mut pending) = shared.pending.lock() {
                    *pending = None;
                }
                approved
            })
        }
    }

    struct Active {
        host: PairingHost,
        code: String,
        started: Instant,
        lifetime: Duration,
        shared: Arc<Shared>,
        /// Set once the person cancels, so the screen shows "cancelled" rather than "closed".
        cancelled: bool,
    }

    #[derive(Default)]
    pub struct PairingService {
        active: Mutex<Option<Active>>,
    }

    impl PairingService {
        pub fn start(
            &self,
            runtime: RuntimeHandle,
            sync_enabled: bool,
            addresses: &[IpAddr],
            lifetime: Duration,
        ) -> Result<PairingView, PairingError> {
            if !sync_enabled {
                return Err(PairingError::SYNC_OFF);
            }
            if addresses.is_empty() {
                return Err(PairingError::NO_ADDRESS);
            }
            let mut slot = self.active.lock().map_err(|_| PairingError::FAILED)?;
            if slot.as_ref().is_some_and(|a| a.host.outcome().is_none()) {
                return Err(PairingError::ALREADY_RUNNING);
            }
            let shared = Arc::new(Shared::default());
            let (host, invitation) = PairingHost::start_for(
                runtime,
                Arc::new(Screen(shared.clone())),
                addresses,
                lifetime,
            )
            .map_err(|error| match error {
                SecurityError::Trust => PairingError::NOT_ADMIN,
                _ => PairingError::FAILED,
            })?;
            let code = invitation.encode().map_err(|_| PairingError::FAILED)?;
            *slot = Some(Active {
                host,
                code,
                started: Instant::now(),
                lifetime,
                shared,
                cancelled: false,
            });
            Ok(view(slot.as_ref()))
        }

        pub fn status(&self) -> PairingView {
            match self.active.lock() {
                Ok(slot) => view(slot.as_ref()),
                Err(_) => PairingView::idle(),
            }
        }

        /// The person's answer for the device that is waiting.
        pub fn decide(&self, approve: bool) -> Result<PairingView, PairingError> {
            let slot = self.active.lock().map_err(|_| PairingError::FAILED)?;
            let active = slot.as_ref().ok_or(PairingError::NOTHING_TO_APPROVE)?;
            let sender = active
                .shared
                .answer
                .lock()
                .ok()
                .and_then(|mut answer| answer.take())
                .ok_or(PairingError::NOTHING_TO_APPROVE)?;
            let _ = sender.send(approve);
            drop(slot);
            // Either answer ends the invitation; give the ceremony a moment to finish so the
            // screen sees the result at once.
            for _ in 0..80 {
                if !matches!(
                    self.status().state,
                    PairingPhase::Approval | PairingPhase::Waiting
                ) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(self.status())
        }

        /// Stops a live invitation; on one that already ended, clears the result.
        pub fn cancel(&self) -> PairingView {
            if let Ok(mut slot) = self.active.lock() {
                match slot.as_mut() {
                    Some(active) if active.host.outcome().is_none() => {
                        active.cancelled = true;
                        active.host.cancel();
                        // The listener thread finishes within moments; wait briefly so the
                        // screen is told the truth.
                        for _ in 0..40 {
                            if active.host.outcome().is_some() {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(25));
                        }
                    }
                    Some(_) => *slot = None,
                    None => {}
                }
            }
            self.status()
        }
    }

    fn view(active: Option<&Active>) -> PairingView {
        let Some(active) = active else {
            return PairingView::idle();
        };
        match active.host.outcome() {
            None => {
                let pending = active.shared.pending.lock().ok().and_then(|p| p.clone());
                PairingView {
                    state: if pending.is_some() {
                        PairingPhase::Approval
                    } else {
                        PairingPhase::Waiting
                    },
                    code: Some(active.code.clone()),
                    seconds_left: Some(
                        active
                            .lifetime
                            .saturating_sub(active.started.elapsed())
                            .as_secs(),
                    ),
                    pending,
                }
            }
            Some(outcome) => PairingView {
                state: match outcome {
                    HostOutcome::Paired => PairingPhase::Paired,
                    HostOutcome::Rejected => PairingPhase::Rejected,
                    HostOutcome::Expired => PairingPhase::Expired,
                    HostOutcome::Cancelled => PairingPhase::Cancelled,
                    HostOutcome::Closed if active.cancelled => PairingPhase::Cancelled,
                    HostOutcome::Closed => PairingPhase::Closed,
                },
                code: None,
                seconds_left: None,
                pending: None,
            },
        }
    }

    /// This device's own address on the local network, found by asking the system which interface
    /// it would use to reach a private address. Nothing is sent.
    pub fn local_addresses() -> Vec<IpAddr> {
        let found = std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|socket| {
                socket.connect("192.0.2.1:9")?;
                socket.local_addr()
            })
            .map(|address| address.ip());
        match found {
            Ok(ip) if crate::storage::pairing_endpoint::local_network(ip) && !ip.is_loopback() => {
                vec![ip]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(not(any(windows, target_os = "android")))]
mod imp {
    use super::*;
    use crate::runtime::RuntimeHandle;
    use std::net::IpAddr;
    use std::time::Duration;

    #[derive(Default)]
    pub struct PairingService;
    impl PairingService {
        pub fn start(
            &self,
            _: RuntimeHandle,
            _: bool,
            _: &[IpAddr],
            _: Duration,
        ) -> Result<PairingView, PairingError> {
            Err(PairingError::UNAVAILABLE)
        }
        pub fn status(&self) -> PairingView {
            PairingView::idle()
        }
        pub fn decide(&self, _: bool) -> Result<PairingView, PairingError> {
            Err(PairingError::UNAVAILABLE)
        }
        pub fn cancel(&self) -> PairingView {
            PairingView::idle()
        }
    }
    pub fn local_addresses() -> Vec<IpAddr> {
        Vec::new()
    }
}

pub use imp::PairingService;

use crate::runtime::RuntimeHandle;
use crate::sync_settings::SyncSettings;
use std::sync::Arc;
use tauri::State;

/// Starts a five-minute invitation. Needs the sync switch ON; opens a listener only until the
/// invitation ends.
#[tauri::command]
pub fn start_pairing(
    runtime: State<'_, RuntimeHandle>,
    settings: State<'_, Arc<SyncSettings>>,
    service: State<'_, PairingService>,
) -> Result<PairingView, PairingError> {
    service.start(
        runtime.inner().clone(),
        settings.enabled(),
        &imp::local_addresses(),
        std::time::Duration::from_secs(crate::storage::enrollment_store::ENROLLMENT_LIFETIME),
    )
}

#[tauri::command]
pub fn get_pairing_status(service: State<'_, PairingService>) -> PairingView {
    service.status()
}

/// The person's answer for the device that is asking.
#[tauri::command]
pub fn decide_pairing(
    service: State<'_, PairingService>,
    approve: bool,
) -> Result<PairingView, PairingError> {
    service.decide(approve)
}

#[tauri::command]
pub fn cancel_pairing(service: State<'_, PairingService>) -> PairingView {
    service.cancel()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_serializes_to_the_contract_shape() {
        let idle = serde_json::to_value(PairingView::idle()).unwrap();
        assert_eq!(idle, serde_json::json!({ "state": "idle" }));
        let live = serde_json::to_value(PairingView {
            state: PairingPhase::Approval,
            code: Some("ARTHUR1:00".into()),
            seconds_left: Some(120),
            pending: Some(PendingView {
                name: "Phone".into(),
                fingerprint: "AB12".into(),
            }),
        })
        .unwrap();
        assert_eq!(
            live,
            serde_json::json!({
                "state": "approval",
                "code": "ARTHUR1:00",
                "secondsLeft": 120,
                "pending": { "name": "Phone", "fingerprint": "AB12" }
            })
        );
    }

    #[test]
    fn errors_serialize_as_code_and_message() {
        let value = serde_json::to_value(PairingError::SYNC_OFF).unwrap();
        assert_eq!(value["code"], "sync_off");
        assert!(value["message"].as_str().is_some_and(|m| !m.is_empty()));
    }
}
