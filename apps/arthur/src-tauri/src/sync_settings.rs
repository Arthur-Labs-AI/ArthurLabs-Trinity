//! The saved "sync" switch: OFF until a person turns it on.
//!
//! Its own small file, like the other settings. A missing or damaged file means OFF, and a switch is
//! persisted before it changes, so a failed write leaves it as it was. This stores a choice only: it
//! starts no network activity and pairs nothing.
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Sync is off until a person turns it on.
pub const DEFAULT_ENABLED: bool = false;

#[derive(Serialize)]
struct SettingsFile {
    enabled: bool,
}

/// Only an object with exactly `{"enabled": <bool>}` counts. (Deriving `Deserialize` alone would also
/// accept a bare list such as `[true]`, and a damaged file must never switch sync on.)
fn parse(bytes: &[u8]) -> Option<bool> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let object = value.as_object().filter(|o| o.len() == 1)?;
    object.get("enabled")?.as_bool()
}

pub struct SyncSettings {
    enabled: AtomicBool,
    path: Option<PathBuf>,
}

impl SyncSettings {
    /// A missing or damaged file means the default (OFF).
    pub fn new(path: PathBuf) -> Self {
        let enabled = std::fs::read(&path)
            .ok()
            .and_then(|bytes| parse(&bytes))
            .unwrap_or(DEFAULT_ENABLED);
        Self {
            enabled: AtomicBool::new(enabled),
            path: Some(path),
        }
    }

    #[cfg(test)]
    pub fn in_memory(enabled: bool) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            path: None,
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Persists first, then switches: if the file cannot be written nothing changes.
    pub fn set(&self, enabled: bool) -> std::io::Result<()> {
        if let Some(path) = &self.path {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let temporary = path.with_extension("tmp");
            std::fs::write(
                &temporary,
                serde_json::to_vec(&SettingsFile { enabled }).unwrap_or_default(),
            )?;
            std::fs::rename(&temporary, path)?;
        }
        self.enabled.store(enabled, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_off_by_default_and_a_missing_or_damaged_file_means_off() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sync").join("settings.json");
        assert!(!SyncSettings::new(path.clone()).enabled());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for damaged in [
            &b""[..],
            b"{",
            b"{\"enabled\":\"yes\"}",
            b"[true]",
            b"{\"enabled\":true,\"extra\":1}",
            b"true",
        ] {
            std::fs::write(&path, damaged).unwrap();
            assert!(!SyncSettings::new(path.clone()).enabled());
        }
    }

    #[test]
    fn the_choice_survives_a_restart_in_both_directions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = SyncSettings::new(path.clone());
        settings.set(true).unwrap();
        assert!(settings.enabled() && SyncSettings::new(path.clone()).enabled());
        settings.set(false).unwrap();
        assert!(!settings.enabled() && !SyncSettings::new(path).enabled());
    }

    #[test]
    fn a_write_that_fails_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        // The path's parent is a file, so the directory cannot be created.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let settings = SyncSettings::new(blocker.join("settings.json"));
        assert!(settings.set(true).is_err());
        assert!(!settings.enabled());
    }
}
