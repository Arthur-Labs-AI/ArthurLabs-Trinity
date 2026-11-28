//! Android microphone recorder: a thin bridge to the Kotlin `AudioPlugin`
//! (`gen/android/app/src/main/java/dev/kaloyan/arthur/AudioPlugin.kt`).

use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, Wry};

use crate::async_util::BoxFuture;

use super::error::VoiceError;
use super::recorder::{MicrophonePermission, Recorder, VoiceStatus};

const PLUGIN_IDENTIFIER: &str = "dev.kaloyan.arthur";
const PLUGIN_CLASS: &str = "AudioPlugin";

pub struct AndroidRecorder {
    handle: PluginHandle<Wry>,
}

#[derive(Serialize)]
struct StartArgs<'a> {
    path: &'a str,
}

#[derive(Deserialize)]
struct PermissionPayload {
    state: String,
}

impl AndroidRecorder {
    async fn call(&self, command: &str, payload: impl Serialize) -> Result<(), VoiceError> {
        self.handle
            .run_mobile_plugin_async::<serde_json::Value>(command, payload)
            .await
            .map(|_| ())
            .map_err(|error| map_plugin_error(&error))
    }
}

/// The Kotlin plugin rejects with one of the contract codes; anything else is a generic failure.
fn map_plugin_error(error: &tauri::plugin::mobile::PluginInvokeError) -> VoiceError {
    use tauri::plugin::mobile::PluginInvokeError::InvokeRejected;
    match error {
        InvokeRejected(response) => match response.code.as_deref() {
            Some("microphone_permission_denied") => VoiceError::MicrophonePermissionDenied,
            Some("already_recording") => VoiceError::AlreadyRecording,
            Some("not_recording") => VoiceError::NotRecording,
            Some("recording_interrupted") => VoiceError::RecordingInterrupted,
            _ => VoiceError::RecordingFailed,
        },
        _ => VoiceError::RecordingFailed,
    }
}

impl Recorder for AndroidRecorder {
    fn start<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, Result<(), VoiceError>> {
        Box::pin(async move {
            let path = path.to_str().ok_or(VoiceError::RecordingFailed)?;
            self.call("startRecording", StartArgs { path }).await
        })
    }

    fn stop<'a>(&'a self) -> BoxFuture<'a, Result<(), VoiceError>> {
        Box::pin(self.call("stopRecording", ()))
    }

    fn cancel<'a>(&'a self) -> BoxFuture<'a, Result<(), VoiceError>> {
        Box::pin(self.call("cancelRecording", ()))
    }

    fn permission<'a>(&'a self) -> BoxFuture<'a, Result<MicrophonePermission, VoiceError>> {
        Box::pin(async move {
            let payload = self
                .handle
                .run_mobile_plugin_async::<PermissionPayload>("getMicrophonePermission", ())
                .await
                .map_err(|error| map_plugin_error(&error))?;
            Ok(parse_permission(&payload.state))
        })
    }

    fn status(&self) -> BoxFuture<'_, Result<VoiceStatus, VoiceError>> {
        Box::pin(async {
            self.handle
                .run_mobile_plugin_async("getRecordingStatus", ())
                .await
                .map_err(|error| map_plugin_error(&error))
        })
    }

    fn open_settings<'a>(&'a self) -> BoxFuture<'a, Result<(), VoiceError>> {
        Box::pin(self.call("openAppSettings", ()))
    }
}

/// The plugin reports one of four words. Anything else is treated as "unknown", which only means Speak may ask.
fn parse_permission(state: &str) -> MicrophonePermission {
    match state {
        "granted" => MicrophonePermission::Granted,
        "denied" => MicrophonePermission::Denied,
        "denied_permanently" => MicrophonePermission::DeniedPermanently,
        _ => MicrophonePermission::Unknown,
    }
}

/// Registers the Kotlin plugin and makes the recorder available as managed state.
pub fn init() -> TauriPlugin<Wry> {
    Builder::new("arthur-audio")
        .setup(|app, api| {
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, PLUGIN_CLASS)?;
            app.manage(Arc::new(AndroidRecorder { handle }));
            Ok(())
        })
        .build()
}

#[derive(Deserialize)]
struct SystemSpeechReply {
    status: String,
    #[serde(default)]
    text: String,
}

#[derive(Serialize)]
struct SystemSpeechArgs<'a> {
    language: &'a str,
    path: Option<&'a str>,
}

impl SystemSpeechReply {
    fn availability(&self) -> crate::stt::SystemStatus {
        use crate::stt::SystemStatus::*;
        match self.status.as_str() {
            "ready" => Ready,
            "unsupported_language" => UnsupportedLanguage,
            "language_not_installed" => LanguageNotInstalled,
            "permission_denied" => PermissionDenied,
            _ => Unavailable,
        }
    }
}

impl crate::stt::system::SystemRecognizer for AndroidRecorder {
    fn availability(
        &self,
        language: crate::stt::selection::SpeechLanguage,
    ) -> BoxFuture<'_, crate::stt::SystemStatus> {
        Box::pin(async move {
            self.handle
                .run_mobile_plugin_async::<SystemSpeechReply>(
                    "systemSpeech",
                    SystemSpeechArgs {
                        language: language.locale(),
                        path: None,
                    },
                )
                .await
                .map_or(crate::stt::SystemStatus::Unavailable, |reply| {
                    reply.availability()
                })
        })
    }

    fn recognize<'a>(
        &'a self,
        path: &'a Path,
        audio: &'a [u8],
        language: crate::stt::selection::SpeechLanguage,
    ) -> BoxFuture<'a, Result<String, crate::stt::SttError>> {
        Box::pin(async move {
            use crate::stt::{pcm, SttError, SystemStatus};
            use std::io::Write;

            struct Scratch(std::path::PathBuf);
            impl Drop for Scratch {
                fn drop(&mut self) {
                    let _ = std::fs::remove_file(&self.0);
                }
            }

            let pcm_path = Scratch(path.with_extension("pcm"));
            let output = pcm_path.0.clone();
            let audio = audio.to_vec();
            tauri::async_runtime::spawn_blocking(move || {
                let samples = pcm::decode_recording(audio)?;
                let file =
                    std::fs::File::create_new(output).map_err(|_| SttError::OnDeviceFailed)?;
                let mut file = std::io::BufWriter::new(file);
                for sample in samples {
                    let sample = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    file.write_all(&sample.to_le_bytes())
                        .map_err(|_| SttError::OnDeviceFailed)?;
                }
                file.flush().map_err(|_| SttError::OnDeviceFailed)
            })
            .await
            .map_err(|_| SttError::OnDeviceFailed)??;
            let path = pcm_path.0.to_str().ok_or(SttError::OnDeviceFailed)?;
            let reply = self
                .handle
                .run_mobile_plugin_async::<SystemSpeechReply>(
                    "systemSpeech",
                    SystemSpeechArgs {
                        language: language.locale(),
                        path: Some(path),
                    },
                )
                .await
                .map_err(|_| SttError::OnDeviceFailed)?;
            match reply.availability() {
                SystemStatus::Ready => Ok(reply.text),
                _ if reply.status == "failed" => Err(SttError::OnDeviceFailed),
                status => Err(SttError::System(status)),
            }
        })
    }
}
