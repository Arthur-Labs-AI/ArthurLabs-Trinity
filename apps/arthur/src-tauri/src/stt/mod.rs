//! Speech-to-text. Audio in, transcript out.
//!
//! This is the native counterpart of the TypeScript `OpenAiSttProvider`
//! (`src/voice/stt/openai_provider.ts`), which cannot run inside the Android
//! app (no Node). It follows the same wire contract: the OpenAI transcription
//! endpoint, `gpt-4o-transcribe`, language left on auto, strictly parsed
//! `{ text }` response.

#[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
pub mod local;
pub mod openai;
#[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
pub(crate) mod pcm;
pub mod recognition;
pub mod selection;
pub mod system;
#[cfg(windows)]
pub mod windows;

use selection::RecognitionChoice;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemStatus {
    Ready,
    Unavailable,
    UnsupportedLanguage,
    LanguageNotInstalled,
    PermissionDenied,
}

use crate::async_util::BoxFuture;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SttError {
    /// No credential is available. No request was made.
    NotConfigured,
    /// The provider could not be reached or timed out.
    Network,
    /// The provider rejected the credential (HTTP 401/403).
    Auth(u16),
    /// The provider answered with another failure status.
    Provider(u16),
    /// The provider answered 2xx with something that is not a transcript.
    Protocol,
    System(SystemStatus),
    LocalModelMissing,
    OnDeviceFailed,
    SelectionChanged,
}

pub trait Transcriber: Send + Sync {
    fn prepare(&self, _choice: RecognitionChoice) -> BoxFuture<'_, Result<(), SttError>> {
        Box::pin(async { Ok(()) })
    }

    fn transcribe_recording<'a>(
        &'a self,
        audio: &'a [u8],
        path: &'a Path,
        _choice: RecognitionChoice,
    ) -> BoxFuture<'a, Result<String, SttError>> {
        self.transcribe(
            audio,
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("recording.m4a"),
        )
    }

    /// `file_name` carries the container type (for example `recording.m4a`).
    fn transcribe<'a>(
        &'a self,
        audio: &'a [u8],
        file_name: &'a str,
    ) -> BoxFuture<'a, Result<String, SttError>>;
}
