//! What this device remembers about the devices it is paired with, for people to read: the name the
//! device gave itself and the last address it was seen at.
//!
//! This is a convenience, never trust: who is paired is decided only by the signed registry, keyed by
//! a fingerprint of each device's key. A missing or damaged file means "nothing remembered", a name is
//! plain text, and a failed write never fails a pairing or a connection. It starts no network activity.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_NAME_CHARS: usize = 48;
const MAX_PEERS: usize = 16;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<IpAddr>,
    /// When a sync with this device last finished (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced: Option<String>,
}

/// The current time as RFC 3339, for "last sync".
pub fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

fn clean_time(text: &str) -> Option<String> {
    time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339)
        .ok()
        .map(|_| text.to_string())
}

/// A fingerprint as the registry shows it ("ab12 cd34 ..."), reduced to one spelling.
pub fn key_of(fingerprint: &str) -> String {
    fingerprint
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn clean_name(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && !name.chars().any(char::is_control))
    .then(|| name.to_string())
}

fn is_key(key: &str) -> bool {
    key.len() == 16
        && key
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn parse(bytes: &[u8]) -> BTreeMap<String, Peer> {
    let Ok(parsed) = serde_json::from_slice::<BTreeMap<String, Peer>>(bytes) else {
        return BTreeMap::new();
    };
    parsed
        .into_iter()
        .filter(|(key, _)| is_key(key))
        .take(MAX_PEERS)
        .map(|(key, peer)| {
            let name = peer.name.as_deref().and_then(clean_name);
            let synced = peer.synced.as_deref().and_then(clean_time);
            (
                key,
                Peer {
                    name,
                    address: peer.address,
                    synced,
                },
            )
        })
        .collect()
}

pub struct PeerBook {
    peers: Mutex<BTreeMap<String, Peer>>,
    path: Option<PathBuf>,
}

impl PeerBook {
    /// A missing or damaged file means nothing is remembered.
    pub fn new(path: PathBuf) -> Self {
        let peers = std::fs::read(&path)
            .map(|bytes| parse(&bytes))
            .unwrap_or_default();
        Self {
            peers: Mutex::new(peers),
            path: Some(path),
        }
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self {
            peers: Mutex::new(BTreeMap::new()),
            path: None,
        }
    }

    pub fn get(&self, fingerprint: &str) -> Option<Peer> {
        self.peers.lock().ok()?.get(&key_of(fingerprint)).cloned()
    }

    /// Remembers that a sync with this device just finished.
    pub fn record_synced(&self, fingerprint: &str, at: &str) {
        let key = key_of(fingerprint);
        let (Some(at), true) = (clean_time(at), is_key(&key)) else {
            return;
        };
        {
            let Ok(mut peers) = self.peers.lock() else {
                return;
            };
            if !peers.contains_key(&key) && peers.len() >= MAX_PEERS {
                return;
            }
            peers.entry(key).or_default().synced = Some(at);
        }
        self.save();
    }

    /// The most recent sync with any device.
    pub fn last_synced(&self) -> Option<String> {
        let peers = self.peers.lock().ok()?;
        peers.values().filter_map(|p| p.synced.clone()).max()
    }

    fn save(&self) {
        let (Some(path), Ok(peers)) = (&self.path, self.peers.lock()) else {
            return;
        };
        // Best effort: this is a convenience, so a failed write changes nothing else.
        let _ = (|| -> std::io::Result<()> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let temporary = path.with_extension("tmp");
            std::fs::write(&temporary, serde_json::to_vec(&*peers).unwrap_or_default())?;
            std::fs::rename(&temporary, path)
        })();
    }

    /// Remembers what is given; `None` never erases what is already known.
    pub fn record(&self, fingerprint: &str, name: Option<&str>, address: Option<IpAddr>) {
        let key = key_of(fingerprint);
        if !is_key(&key) {
            return;
        }
        let Ok(mut peers) = self.peers.lock() else {
            return;
        };
        if !peers.contains_key(&key) && peers.len() >= MAX_PEERS {
            return;
        }
        let entry = peers.entry(key).or_default();
        if let Some(name) = name.and_then(clean_name) {
            entry.name = Some(name);
        }
        if address.is_some() {
            entry.address = address;
        }
        if let Some(path) = &self.path {
            // Best effort: this is a convenience, so a failed write changes nothing else.
            let _ = (|| -> std::io::Result<()> {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let temporary = path.with_extension("tmp");
                std::fs::write(&temporary, serde_json::to_vec(&*peers).unwrap_or_default())?;
                std::fs::rename(&temporary, path)
            })();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FP: &str = "ab12 cd34 ef56 7890";
    fn ip(last: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, last])
    }

    #[test]
    fn it_remembers_a_name_and_an_address_and_one_never_erases_the_other() {
        let book = PeerBook::in_memory();
        assert_eq!(book.get(FP), None);
        book.record(FP, Some("  Pixel phone "), None);
        book.record("AB12CD34EF567890", None, Some(ip(7)));
        let peer = book.get("ab12cd34ef567890").unwrap();
        assert_eq!(peer.name.as_deref(), Some("Pixel phone"));
        assert_eq!(peer.address, Some(ip(7)));
        book.record(FP, None, Some(ip(9)));
        assert_eq!(book.get(FP).unwrap().address, Some(ip(9)));
        assert_eq!(book.get(FP).unwrap().name.as_deref(), Some("Pixel phone"));
    }

    #[test]
    fn it_refuses_a_bad_fingerprint_and_a_bad_name() {
        let book = PeerBook::in_memory();
        book.record("not a fingerprint", Some("x"), None);
        book.record("ab12cd34ef56789", Some("x"), None);
        assert_eq!(book.get("not a fingerprint"), None);
        book.record(FP, Some("bad\nname"), None);
        book.record(FP, Some(&"x".repeat(49)), Some(ip(1)));
        let peer = book.get(FP).unwrap();
        assert_eq!(peer.name, None);
        assert_eq!(peer.address, Some(ip(1)));
    }

    #[test]
    fn it_survives_a_restart_and_a_damaged_file_means_nothing() {
        let dir = std::env::temp_dir().join(format!("arthur-peers-{}", uuid::Uuid::new_v4()));
        let path = dir.join("sync").join("peers.json");
        PeerBook::new(path.clone()).record(FP, Some("Pixel phone"), Some(ip(7)));
        let again = PeerBook::new(path.clone());
        assert_eq!(again.get(FP).unwrap().name.as_deref(), Some("Pixel phone"));
        std::fs::write(&path, b"[true]").unwrap();
        assert_eq!(PeerBook::new(path.clone()).get(FP), None);
        std::fs::write(
            &path,
            br#"{"ab12cd34ef567890":{"name":"a\u0007b","address":"nope"}}"#,
        )
        .unwrap();
        assert_eq!(PeerBook::new(path).get(FP), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
