use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechMode {
    #[default]
    System,
    Local,
    Cloud,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpeechLanguage {
    #[default]
    En,
    Bg,
}

impl SpeechLanguage {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Bg => "bg",
        }
    }

    pub fn locale(self) -> &'static str {
        match self {
            Self::En => "en-US",
            Self::Bg => "bg-BG",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecognitionChoice {
    pub mode: SpeechMode,
    pub language: SpeechLanguage,
}

pub struct ModeSetting {
    path: PathBuf,
    mode: Mutex<SpeechMode>,
}

impl ModeSetting {
    pub fn new(path: PathBuf) -> Self {
        // Missing, corrupt and future values all default to a device-only mode.
        let mode = std::fs::read(&path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        Self {
            path,
            mode: Mutex::new(mode),
        }
    }

    /// Records a mode once, on the first launch that has none. A saved choice, or an
    /// unreadable file, is left alone.
    pub fn initialize(&self, mode: SpeechMode) -> std::io::Result<()> {
        if self.path.try_exists()? {
            return Ok(());
        }
        self.set(mode)
    }

    pub fn get(&self) -> SpeechMode {
        *self.mode.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn set(&self, mode: SpeechMode) -> std::io::Result<()> {
        let mut current = self.mode.lock().unwrap_or_else(|error| error.into_inner());
        let pending = self.path.with_extension("tmp");
        std::fs::write(&pending, serde_json::to_vec(&mode)?)?;
        std::fs::rename(pending, &self.path)?;
        *current = mode;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_launch_mode_is_recorded_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("speech-mode.json");
        ModeSetting::new(path.clone())
            .initialize(SpeechMode::Cloud)
            .unwrap();
        let reopened = ModeSetting::new(path);
        assert_eq!(reopened.get(), SpeechMode::Cloud);
        reopened.initialize(SpeechMode::System).unwrap();
        assert_eq!(reopened.get(), SpeechMode::Cloud);
    }

    #[test]
    fn mode_survives_restart_and_unreadable_settings_do_not_enable_cloud() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("speech-mode.json");
        let settings = ModeSetting::new(path.clone());
        assert_eq!(settings.get(), SpeechMode::System);
        settings.set(SpeechMode::Local).unwrap();
        assert_eq!(ModeSetting::new(path.clone()).get(), SpeechMode::Local);
        std::fs::write(&path, b"illegal value").unwrap();
        assert_eq!(ModeSetting::new(path).get(), SpeechMode::System);
    }
}
