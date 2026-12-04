use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Once;

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use whisper_rs::whisper_rs_sys::ggml_log_level;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use super::{pcm, selection::SpeechLanguage, SttError};

const SIZE: u64 = 59_707_625;
const CHECKSUM: &str = "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898";
const URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin";

static DISABLE_NATIVE_LOGS: Once = Once::new();

unsafe extern "C" fn drop_log(
    _: ggml_log_level,
    _: *const std::ffi::c_char,
    _: *mut std::ffi::c_void,
) {
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub state: &'static str,
    pub received_bytes: u64,
    pub total_bytes: u64,
}

pub struct LocalModel {
    path: PathBuf,
    operation: Mutex<()>,
    progress: AtomicU64,
    bundled: bool,
}

impl LocalModel {
    pub fn new(dir: &Path) -> Self {
        let path = dir.join("whisper-base-q5_1.bin");
        let _ = std::fs::remove_file(path.with_extension("part"));
        Self {
            path,
            operation: Mutex::new(()),
            progress: AtomicU64::new(0),
            bundled: false,
        }
    }

    #[cfg(all(target_os = "macos", feature = "bundled-models"))]
    pub fn bundled(path: PathBuf) -> Self {
        Self {
            path,
            operation: Mutex::new(()),
            progress: AtomicU64::new(0),
            bundled: true,
        }
    }

    pub fn is_bundled(&self) -> bool {
        self.bundled
    }

    pub fn installed(&self) -> bool {
        self.path
            .metadata()
            .is_ok_and(|file| file.is_file() && file.len() == SIZE)
    }

    pub fn status(&self) -> ModelStatus {
        let (state, received_bytes) = if self.operation.try_lock().is_err() {
            ("downloading", self.progress.load(Ordering::Relaxed))
        } else if self.installed() {
            ("ready", SIZE)
        } else if self.bundled {
            ("unavailable", 0)
        } else {
            ("missing", 0)
        };
        ModelStatus {
            state,
            received_bytes,
            total_bytes: SIZE,
        }
    }

    pub fn delete(&self) -> Result<(), &'static str> {
        if self.bundled {
            return Err("The bundled Whisper model cannot be deleted.");
        }
        let _operation = self
            .operation
            .try_lock()
            .map_err(|_| "Wait for the model download to finish.")?;
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err("The Whisper model could not be deleted."),
        }
    }

    pub async fn download(&self) -> Result<(), &'static str> {
        if self.bundled {
            return Err("Reinstall Arthur Studio to restore the bundled Whisper model.");
        }
        let _operation = self
            .operation
            .try_lock()
            .map_err(|_| "A model download is already running.")?;
        let pending = self.path.with_extension("part");
        self.progress.store(0, Ordering::Relaxed);
        let result = self.download_to(&pending).await;
        if result.is_err() {
            let _ = std::fs::remove_file(pending);
        }
        result
    }

    async fn download_to(&self, pending: &Path) -> Result<(), &'static str> {
        const NETWORK: &str = "The model download failed. Check your connection and try again.";
        const STORAGE: &str = "The model could not be saved. Check available storage.";
        let client = reqwest::Client::builder()
            // No total limit: a slow but progressing download must be able to finish.
            .connect_timeout(std::time::Duration::from_secs(30))
            .read_timeout(std::time::Duration::from_secs(60))
            .https_only(true)
            .build()
            .map_err(|_| NETWORK)?;
        let mut response = client
            .get(URL)
            .send()
            .await
            .map_err(|_| NETWORK)?
            .error_for_status()
            .map_err(|_| NETWORK)?;
        let mut file =
            std::io::BufWriter::new(std::fs::File::create_new(pending).map_err(|_| STORAGE)?);
        let mut digest = Sha256::new();
        let mut bytes = 0;
        while let Some(chunk) = response.chunk().await.map_err(|_| NETWORK)? {
            bytes += chunk.len() as u64;
            if bytes > SIZE {
                return Err("The downloaded Whisper model failed verification.");
            }
            file.write_all(&chunk).map_err(|_| STORAGE)?;
            digest.update(&chunk);
            self.progress.store(bytes, Ordering::Relaxed);
        }
        if bytes != SIZE || format!("{:x}", digest.finalize()) != CHECKSUM {
            return Err("The downloaded Whisper model failed verification.");
        }
        file.flush().map_err(|_| STORAGE)?;
        file.get_ref().sync_all().map_err(|_| STORAGE)?;
        drop(file);
        std::fs::rename(pending, &self.path).map_err(|_| STORAGE)
    }

    pub async fn transcribe(
        &self,
        audio: &[u8],
        language: SpeechLanguage,
    ) -> Result<String, SttError> {
        if !self.installed() {
            return Err(SttError::LocalModelMissing);
        }
        let path = self.path.clone();
        let audio = audio.to_vec();
        tauri::async_runtime::spawn_blocking(move || recognize(&path, audio, language))
            .await
            .map_err(|_| SttError::OnDeviceFailed)?
    }
}

fn recognize(path: &Path, audio: Vec<u8>, language: SpeechLanguage) -> Result<String, SttError> {
    let mut file = std::fs::File::open(path).map_err(|_| SttError::LocalModelMissing)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 32768];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| SttError::LocalModelMissing)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    if format!("{:x}", digest.finalize()) != CHECKSUM {
        return Err(SttError::LocalModelMissing);
    }
    let pcm = pcm::decode_recording(audio)?;
    // Debug builds of whisper.cpp can log spoken tokens.
    DISABLE_NATIVE_LOGS.call_once(|| unsafe {
        whisper_rs::set_log_callback(Some(drop_log), std::ptr::null_mut());
    });
    let mut context_params = WhisperContextParameters::default();
    context_params.use_gpu(false);
    let context = WhisperContext::new_with_params(path, context_params)
        .map_err(|_| SttError::OnDeviceFailed)?;
    let mut state = context
        .create_state()
        .map_err(|_| SttError::OnDeviceFailed)?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(language.code()));
    params.set_n_threads(4);
    params.set_no_context(true);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    state
        .full(params, &pcm)
        .map_err(|_| SttError::OnDeviceFailed)?;
    let mut result = String::new();
    for segment in state.as_iter() {
        result.push_str(segment.to_str().map_err(|_| SttError::OnDeviceFailed)?);
    }
    Ok(result)
}
