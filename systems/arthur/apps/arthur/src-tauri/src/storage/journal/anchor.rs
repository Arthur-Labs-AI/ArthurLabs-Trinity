//! Journal tip anchor: the evidence that lets a restart KEEP its incarnation.
//!
//! The database alone cannot prove it was not rolled back, because a restored
//! backup restores its own bookkeeping too. The anchor is a tiny record kept
//! OUTSIDE the database (next to it in the owned data root) holding the last
//! committed (incarnation, sequence, hash). On activation the journal keeps the
//! incarnation only if the database still contains that exact tip; any mismatch,
//! missing or unreadable anchor means "rollback suspected" and rotates, exactly as
//! before. The anchor lagging behind the database (a crash between COMMIT and the
//! anchor write) is safe and keeps the incarnation; the anchor being AHEAD of the
//! database is a rollback.
//!
//! Limits: a restore of the database AND the anchor together (a whole-disk image
//! restore) cannot be detected here; that needs a monotonic counter outside the
//! device and is not claimed.
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAGIC: &str = "arthur-journal-anchor-v1";
pub(super) const FILE_NAME: &str = "journal-anchor.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Anchor {
    pub origin: String,
    pub incarnation: String,
    pub seq: i64,
    pub hash: [u8; 32],
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}
fn body(a: &Anchor) -> String {
    format!(
        "{MAGIC} {} {} {} {}",
        a.origin,
        a.incarnation,
        a.seq,
        hex(&a.hash)
    )
}
fn checksum(body: &str) -> String {
    hex(&Sha256::digest(body.as_bytes()))
}

impl Anchor {
    pub(super) fn path(root: &Path) -> PathBuf {
        root.join(FILE_NAME)
    }
    /// Missing, unreadable, malformed or checksum-mismatched anchors are all `None`.
    pub(super) fn read(path: &Path) -> Option<Anchor> {
        let text = std::fs::read_to_string(path).ok()?;
        let line = text.trim_end_matches(['\r', '\n']);
        let (content, sum) = line.rsplit_once(' ')?;
        if checksum(content) != sum {
            return None;
        }
        let mut parts = content.split(' ');
        if parts.next()? != MAGIC {
            return None;
        }
        let origin = parts.next()?.to_string();
        let incarnation = parts.next()?.to_string();
        let seq: i64 = parts.next()?.parse().ok()?;
        let hash = unhex32(parts.next()?)?;
        if parts.next().is_some() || seq < 0 {
            return None;
        }
        Some(Anchor {
            origin,
            incarnation,
            seq,
            hash,
        })
    }
    /// Atomic replace: write a sibling file, flush it to disk, then rename over.
    pub(super) fn write(&self, path: &Path) -> std::io::Result<()> {
        let content = body(self);
        let line = format!("{content} {}\n", checksum(&content));
        let temp = path.with_extension("tmp");
        {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(line.as_bytes())?;
            file.sync_all()?;
        }
        std::fs::rename(&temp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Anchor {
        Anchor {
            origin: "o".into(),
            incarnation: "i".into(),
            seq: 7,
            hash: [9; 32],
        }
    }

    #[test]
    fn round_trips_and_rejects_every_kind_of_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = Anchor::path(dir.path());
        assert_eq!(Anchor::read(&path), None);
        sample().write(&path).unwrap();
        assert_eq!(Anchor::read(&path), Some(sample()));
        let good = std::fs::read_to_string(&path).unwrap();
        for bad in [
            good.replace(" 7 ", " 8 "),
            good.replace(MAGIC, "arthur-journal-anchor-v0"),
            good.trim_end().to_string() + "0",
            String::new(),
            "garbage".to_string(),
        ] {
            std::fs::write(&path, bad).unwrap();
            assert_eq!(Anchor::read(&path), None);
        }
    }
}
