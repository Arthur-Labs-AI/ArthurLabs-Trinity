use crate::stt::recognition::{Recognition, RecognitionSettings};
use crate::stt::selection::{RecognitionChoice, SpeechLanguage, SpeechMode};
use crate::stt::SystemStatus;
use std::sync::Arc;
use tauri::State;

use crate::audio::error::VoiceError;
use crate::audio::recorder::{MicrophonePermission, VoiceStatus};
use crate::audio::voice_capture::VoiceCaptureService;
use crate::runtime::RuntimeHandle;
use crate::storage::capture_store::Capture;

#[tauri::command]
pub async fn start_voice_capture(
    voice: State<'_, VoiceCaptureService>,
    recognition: State<'_, Arc<Recognition>>,
    project_id: Option<String>,
    language: Option<SpeechLanguage>,
    expected_mode: Option<SpeechMode>,
) -> Result<(), VoiceError> {
    let mode = recognition.mode();
    if expected_mode.is_some_and(|expected| expected != mode) {
        return Err(VoiceError::from(crate::stt::SttError::SelectionChanged));
    }
    voice
        .start_with(
            project_id,
            RecognitionChoice {
                mode,
                language: language.unwrap_or_default(),
            },
        )
        .await
}

/// Stops recording, transcribes, and returns the persisted voice Capture.
#[tauri::command]
pub async fn finish_voice_capture(
    voice: State<'_, VoiceCaptureService>,
    store: State<'_, RuntimeHandle>,
) -> Result<Capture, VoiceError> {
    voice.stop(&store).await
}

#[tauri::command]
pub async fn cancel_voice_capture(voice: State<'_, VoiceCaptureService>) -> Result<(), VoiceError> {
    voice.cancel().await
}

/// Transcribes the recording kept after a retryable failure, without recording again. Returns the persisted Capture.
#[tauri::command]
pub async fn retry_voice_transcription(
    voice: State<'_, VoiceCaptureService>,
    store: State<'_, RuntimeHandle>,
) -> Result<Capture, VoiceError> {
    voice.retry(&store).await
}

/// Deletes the kept recording. Always succeeds; there may be nothing to delete.
#[tauri::command]
pub fn discard_voice_recording(voice: State<'_, VoiceCaptureService>) -> Result<(), VoiceError> {
    voice.discard();
    Ok(())
}

/// The microphone permission, read without asking.
#[tauri::command]
pub async fn get_microphone_permission(
    voice: State<'_, VoiceCaptureService>,
) -> Result<MicrophonePermission, VoiceError> {
    voice.microphone_permission().await
}

/// Opens this app's page in the system settings.
#[tauri::command]
pub async fn open_app_settings(voice: State<'_, VoiceCaptureService>) -> Result<(), VoiceError> {
    voice.open_app_settings().await
}

#[tauri::command]
pub async fn get_voice_status(
    voice: State<'_, VoiceCaptureService>,
) -> Result<VoiceStatus, VoiceError> {
    voice.status().await
}

#[tauri::command]
pub fn get_voice_recognition(recognition: State<'_, Arc<Recognition>>) -> RecognitionSettings {
    recognition.settings()
}

#[tauri::command]
pub fn set_voice_recognition_mode(
    recognition: State<'_, Arc<Recognition>>,
    mode: SpeechMode,
) -> Result<RecognitionSettings, &'static str> {
    recognition.set_mode(mode)
}

#[tauri::command]
pub async fn check_system_speech(
    recognition: State<'_, Arc<Recognition>>,
    language: SpeechLanguage,
) -> Result<SystemStatus, &'static str> {
    Ok(recognition.system_status(language).await)
}

#[tauri::command]
pub async fn download_whisper_model(
    recognition: State<'_, Arc<Recognition>>,
) -> Result<RecognitionSettings, &'static str> {
    recognition.download_model().await
}

#[tauri::command]
pub fn delete_whisper_model(
    recognition: State<'_, Arc<Recognition>>,
) -> Result<RecognitionSettings, &'static str> {
    recognition.delete_model()
}
