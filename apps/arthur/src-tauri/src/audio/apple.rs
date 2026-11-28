//! Bridge to AVFoundation microphone capture on Apple platforms.
use std::ffi::{c_char, CString};
use std::path::Path;
#[cfg(target_os = "ios")]
use std::sync::OnceLock;

use tokio::sync::oneshot;

use crate::async_util::BoxFuture;

use super::error::VoiceError;
use super::recorder::{MicrophonePermission, Recorder, VoicePhase, VoiceStatus};

pub struct AppleRecorder;

#[repr(i32)]
enum Command {
    Start = 0,
    Stop,
    Cancel,
    Permission,
    Settings,
    Status,
}

type Reply = Result<(i32, u32, f32), VoiceError>;
type ReplySender = oneshot::Sender<Reply>;
type Completion = extern "C" fn(usize, i32, i32, u32, f32);

#[cfg(target_os = "ios")]
type Dispatch = extern "C" fn(i32, *const c_char, usize, Completion);
#[cfg(target_os = "ios")]
static DISPATCH: OnceLock<Dispatch> = OnceLock::new();

// The iOS executable installs its Swift entry point before starting Tauri.
#[cfg(target_os = "ios")]
#[no_mangle]
pub extern "C" fn arthur_install_ios_audio(dispatch: Dispatch) {
    let _ = DISPATCH.set(dispatch);
}

extern "C" fn complete(context: usize, code: i32, value: i32, elapsed_ms: u32, level: f32) {
    // Swift owns this context after dispatch and completes it exactly once, including errors.
    let sender = unsafe { Box::from_raw(context as *mut ReplySender) };
    let result = match code {
        0 => Ok((value, elapsed_ms, level)),
        1 => Err(VoiceError::MicrophonePermissionDenied),
        2 => Err(VoiceError::AlreadyRecording),
        3 => Err(VoiceError::NotRecording),
        4 => Err(VoiceError::RecordingInterrupted),
        _ => Err(VoiceError::RecordingFailed),
    };
    let _ = sender.send(result);
}

#[cfg(target_os = "macos")]
extern "C" {
    fn arthur_macos_audio(command: i32, path: *const c_char, context: usize, done: Completion);
}

async fn call(command: Command, path: Option<CString>) -> Reply {
    #[cfg(target_os = "ios")]
    let dispatch = DISPATCH.get().ok_or(VoiceError::Unavailable)?;
    let (sender, reply) = oneshot::channel();
    let context = Box::into_raw(Box::new(sender)) as usize;
    let path = path.as_ref().map_or(std::ptr::null(), |path| path.as_ptr());
    // Both bridges copy the optional path before dispatching to the main queue.
    #[cfg(target_os = "ios")]
    dispatch(command as i32, path, context, complete);
    #[cfg(target_os = "macos")]
    unsafe {
        arthur_macos_audio(command as i32, path, context, complete);
    }
    reply.await.map_err(|_| VoiceError::RecordingFailed)?
}

impl Recorder for AppleRecorder {
    fn start<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, Result<(), VoiceError>> {
        Box::pin(async move {
            let path = path.to_str().ok_or(VoiceError::RecordingFailed)?;
            let path = CString::new(path).map_err(|_| VoiceError::RecordingFailed)?;
            call(Command::Start, Some(path)).await.map(|_| ())
        })
    }

    fn stop(&self) -> BoxFuture<'_, Result<(), VoiceError>> {
        Box::pin(async { call(Command::Stop, None).await.map(|_| ()) })
    }

    fn cancel(&self) -> BoxFuture<'_, Result<(), VoiceError>> {
        Box::pin(async { call(Command::Cancel, None).await.map(|_| ()) })
    }

    fn permission(&self) -> BoxFuture<'_, Result<MicrophonePermission, VoiceError>> {
        Box::pin(async {
            let (value, _, _) = call(Command::Permission, None).await?;
            Ok(match value {
                1 => MicrophonePermission::Granted,
                2 => MicrophonePermission::DeniedPermanently,
                _ => MicrophonePermission::Unknown,
            })
        })
    }

    fn status(&self) -> BoxFuture<'_, Result<VoiceStatus, VoiceError>> {
        Box::pin(async {
            let (value, elapsed_ms, level) = call(Command::Status, None).await?;
            let phase = match value {
                0 => VoicePhase::Idle,
                1 => VoicePhase::RequestingPermission,
                2 => VoicePhase::Starting,
                3 => VoicePhase::Recording,
                4 => VoicePhase::Ready,
                5 => VoicePhase::Interrupted,
                6 => VoicePhase::Failed,
                7 => VoicePhase::Finalizing,
                _ => return Err(VoiceError::RecordingFailed),
            };
            Ok(VoiceStatus {
                phase,
                elapsed_ms,
                level,
            })
        })
    }

    fn open_settings(&self) -> BoxFuture<'_, Result<(), VoiceError>> {
        Box::pin(async { call(Command::Settings, None).await.map(|_| ()) })
    }
}
