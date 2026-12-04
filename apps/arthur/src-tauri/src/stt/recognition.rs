use std::{path::Path, sync::Arc};

use crate::async_util::BoxFuture;
use serde::Serialize;

use super::{
    selection::{ModeSetting, RecognitionChoice, SpeechLanguage, SpeechMode},
    system::SystemRecognizer,
    SttError, SystemStatus, Transcriber,
};

pub struct Recognition {
    setting: ModeSetting,
    cloud: Arc<dyn Transcriber>,
    system: Arc<dyn SystemRecognizer>,
    #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
    local: super::local::LocalModel,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecognitionSettings {
    mode: SpeechMode,
    model_state: &'static str,
    received_bytes: u64,
    total_bytes: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    model_bundled: bool,
}

impl Recognition {
    pub fn new(dir: &Path, cloud: Arc<dyn Transcriber>, system: Arc<dyn SystemRecognizer>) -> Self {
        Self {
            setting: ModeSetting::new(dir.join("speech-mode.json")),
            cloud,
            system,
            #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
            local: super::local::LocalModel::new(dir),
        }
    }

    #[cfg(all(target_os = "macos", feature = "bundled-models"))]
    pub fn with_bundled_model(mut self, resource_dir: &Path) -> Self {
        self.local =
            super::local::LocalModel::bundled(resource_dir.join("models/whisper-base-q5_1.bin"));
        self
    }

    /// Android installs from before speech modes transcribed in the cloud. One that already
    /// has the key keeps doing so; every other install starts on System.
    pub fn initialize_mode(&self, used_cloud: bool) {
        let mode = if used_cloud {
            SpeechMode::Cloud
        } else {
            SpeechMode::System
        };
        // If this cannot be saved the mode stays System and the next launch tries again.
        let _ = self.setting.initialize(mode);
    }

    pub fn mode(&self) -> SpeechMode {
        self.setting.get()
    }

    pub fn set_mode(&self, mode: SpeechMode) -> Result<RecognitionSettings, &'static str> {
        self.setting
            .set(mode)
            .map_err(|_| "The speech recognition mode could not be saved.")?;
        Ok(self.settings())
    }

    pub fn settings(&self) -> RecognitionSettings {
        #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
        let (model_state, received_bytes, total_bytes, model_bundled) = {
            let model = self.local.status();
            (
                model.state,
                model.received_bytes,
                model.total_bytes,
                self.local.is_bundled(),
            )
        };
        #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos", windows)))]
        let (model_state, received_bytes, total_bytes, model_bundled) =
            ("unavailable", 0, 0, false);
        RecognitionSettings {
            mode: self.mode(),
            model_state,
            received_bytes,
            total_bytes,
            model_bundled,
        }
    }

    pub async fn system_status(&self, language: SpeechLanguage) -> SystemStatus {
        self.system.availability(language).await
    }

    pub async fn download_model(&self) -> Result<RecognitionSettings, &'static str> {
        #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
        {
            self.local.download().await?;
            Ok(self.settings())
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos", windows)))]
        Err("The Whisper model is unavailable on this platform.")
    }

    pub fn delete_model(&self) -> Result<RecognitionSettings, &'static str> {
        #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
        {
            self.local.delete()?;
            Ok(self.settings())
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos", windows)))]
        Err("The Whisper model is unavailable on this platform.")
    }

    async fn transcribe_local(
        &self,
        _audio: &[u8],
        _language: SpeechLanguage,
    ) -> Result<String, SttError> {
        #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos", windows))]
        {
            self.local.transcribe(_audio, _language).await
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos", windows)))]
        Err(SttError::LocalModelMissing)
    }
}

impl Transcriber for Recognition {
    fn prepare(&self, choice: RecognitionChoice) -> BoxFuture<'_, Result<(), SttError>> {
        Box::pin(async move {
            if choice.mode == SpeechMode::System {
                let status = self.system.availability(choice.language).await;
                if !matches!(status, SystemStatus::Ready | SystemStatus::PermissionDenied) {
                    return Err(SttError::System(status));
                }
            }
            if choice.mode == SpeechMode::Local && self.settings().model_state != "ready" {
                return Err(SttError::LocalModelMissing);
            }
            Ok(())
        })
    }

    fn transcribe_recording<'a>(
        &'a self,
        audio: &'a [u8],
        path: &'a Path,
        choice: RecognitionChoice,
    ) -> BoxFuture<'a, Result<String, SttError>> {
        Box::pin(async move {
            match choice.mode {
                SpeechMode::System => self.system.recognize(path, audio, choice.language).await,
                SpeechMode::Local => self.transcribe_local(audio, choice.language).await,
                SpeechMode::Cloud => self.cloud.transcribe_recording(audio, path, choice).await,
            }
        })
    }

    fn transcribe<'a>(
        &'a self,
        _: &'a [u8],
        _: &'a str,
    ) -> BoxFuture<'a, Result<String, SttError>> {
        // A recording must carry its explicit mode. An unscoped call cannot enable Cloud.
        Box::pin(async { Err(SttError::OnDeviceFailed) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Cloud(AtomicUsize);
    impl Transcriber for Cloud {
        fn transcribe<'a>(
            &'a self,
            _: &'a [u8],
            _: &'a str,
        ) -> BoxFuture<'a, Result<String, SttError>> {
            Box::pin(async {
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok("cloud".into())
            })
        }
    }

    struct Device;
    impl SystemRecognizer for Device {
        fn availability(&self, language: SpeechLanguage) -> BoxFuture<'_, SystemStatus> {
            Box::pin(async move {
                if language == SpeechLanguage::Bg {
                    SystemStatus::UnsupportedLanguage
                } else {
                    SystemStatus::Ready
                }
            })
        }
        fn recognize<'a>(
            &'a self,
            _: &'a Path,
            _: &'a [u8],
            language: SpeechLanguage,
        ) -> BoxFuture<'a, Result<String, SttError>> {
            Box::pin(async move {
                match self.availability(language).await {
                    SystemStatus::Ready => Ok("system".into()),
                    status => Err(SttError::System(status)),
                }
            })
        }
    }

    #[test]
    fn capture_choice_is_explicit_and_on_device_failures_never_call_cloud() {
        let dir = tempfile::tempdir().unwrap();
        let cloud = Arc::new(Cloud(AtomicUsize::new(0)));
        let engines = Recognition::new(dir.path(), cloud.clone(), Arc::new(Device));
        let select = |mode, language| RecognitionChoice { mode, language };
        let path = Path::new("clip.m4a");
        tauri::async_runtime::block_on(async {
            assert_eq!(engines.mode(), SpeechMode::System);
            let system = select(SpeechMode::System, SpeechLanguage::En);
            engines.set_mode(SpeechMode::Cloud).unwrap();
            assert_eq!(
                engines
                    .transcribe_recording(b"test", path, system)
                    .await
                    .unwrap(),
                "system"
            );
            let unsupported = select(SpeechMode::System, SpeechLanguage::Bg);
            assert_eq!(
                engines.prepare(unsupported).await,
                Err(SttError::System(SystemStatus::UnsupportedLanguage))
            );
            assert_eq!(
                engines
                    .transcribe_recording(b"test", path, unsupported)
                    .await,
                Err(SttError::System(SystemStatus::UnsupportedLanguage))
            );
            let local = select(SpeechMode::Local, SpeechLanguage::Bg);
            assert_eq!(
                engines.prepare(local).await,
                Err(SttError::LocalModelMissing)
            );
            assert_eq!(
                engines.transcribe_recording(b"test", path, local).await,
                Err(SttError::LocalModelMissing)
            );
            assert_eq!(cloud.0.load(Ordering::Relaxed), 0);
            assert_eq!(
                engines
                    .transcribe_recording(
                        b"test",
                        path,
                        select(SpeechMode::Cloud, SpeechLanguage::Bg)
                    )
                    .await
                    .unwrap(),
                "cloud"
            );
            assert_eq!(cloud.0.load(Ordering::Relaxed), 1);
        });
    }
}
