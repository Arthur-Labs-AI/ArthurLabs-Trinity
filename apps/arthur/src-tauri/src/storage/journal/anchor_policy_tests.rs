//! Incarnation policy: keep across restarts, rotate only when a rollback is
//! suspected. Synthetic v10 on disk; the anchor file lives next to the database.
use super::anchor::Anchor;
use super::storage::{JournalKernel, Limits};
use super::storage_tests::upgrade;
use crate::storage::capture_store::{CaptureStore, CreateCaptureInput};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

struct Disk {
    dir: tempfile::TempDir,
}
impl Disk {
    fn new() -> (Self, CaptureStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = CaptureStore::open_v9(&dir.path().join("synthetic-v10.db")).unwrap();
        upgrade(&store);
        (Self { dir }, store)
    }
    fn db(&self) -> PathBuf {
        self.dir.path().join("synthetic-v10.db")
    }
    fn anchor(&self) -> PathBuf {
        Anchor::path(self.dir.path())
    }
    fn backup(&self) -> PathBuf {
        self.dir.path().join("backup.db")
    }
    /// The production v9 opener refuses v10, so reopen the raw synthetic file.
    fn reopen(&self) -> CaptureStore {
        let c = Connection::open(self.db()).unwrap();
        assert_eq!(
            c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            10
        );
        c.pragma_update(None, "foreign_keys", true).unwrap();
        c.pragma_update(None, "synchronous", "FULL").unwrap();
        let store = CaptureStore::open_v9_in_memory().unwrap();
        *store.connection.lock().unwrap() = c;
        store
    }
}
fn write(k: &JournalKernel<'_>, text: &str) {
    k.write(|w| {
        w.create_capture(CreateCaptureInput {
            source: "text".into(),
            content: text.into(),
            project_id: None,
        })
    })
    .unwrap();
}
fn activate<'a>(disk: &Disk, store: &'a CaptureStore) -> JournalKernel<'a> {
    JournalKernel::activate_persistent(store, Limits::candidate(), disk.anchor()).unwrap()
}
fn incarnations(s: &CaptureStore) -> Vec<(String, String)> {
    let c = s.connection.lock().unwrap();
    let mut q = c
        .prepare("SELECT incarnation,status FROM sync_origins ORDER BY rowid")
        .unwrap();
    q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}
fn bundles(s: &CaptureStore) -> Vec<(String, i64)> {
    let c = s.connection.lock().unwrap();
    let mut q = c
        .prepare("SELECT incarnation,origin_seq FROM sync_bundles ORDER BY rowid")
        .unwrap();
    q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}
fn hash_at(s: &CaptureStore, seq: i64) -> [u8; 32] {
    let v: Vec<u8> = s
        .connection
        .lock()
        .unwrap()
        .query_row(
            "SELECT canonical_hash FROM sync_bundles WHERE origin_seq=?1",
            [seq],
            |r| r.get(0),
        )
        .unwrap();
    v.try_into().unwrap()
}
fn copy(from: &Path, to: &Path) {
    std::fs::copy(from, to).unwrap();
}

#[test]
fn a01_a_clean_restart_keeps_the_incarnation_and_continues_the_sequence() {
    let (disk, store) = Disk::new();
    {
        let k = activate(&disk, &store);
        assert!(!k.incarnation_continued(), "first ever activation is new");
        write(&k, "one");
    }
    drop(store);
    let store = disk.reopen();
    {
        let k = activate(&disk, &store);
        assert!(k.incarnation_continued());
        write(&k, "two");
    }
    drop(store);
    let store = disk.reopen();
    {
        let k = activate(&disk, &store);
        assert!(k.incarnation_continued());
        write(&k, "three");
    }
    let all = incarnations(&store);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].1, "active");
    let seqs: Vec<i64> = bundles(&store).into_iter().map(|b| b.1).collect();
    assert_eq!(seqs, vec![1, 2, 3]);
    assert!(bundles(&store).iter().all(|b| b.0 == all[0].0));
}

#[test]
fn a02_an_anchor_that_lags_the_database_still_keeps_the_incarnation() {
    // Crash between COMMIT and the anchor write: the database is ahead, which is safe.
    let (disk, store) = Disk::new();
    {
        let k = activate(&disk, &store);
        write(&k, "one");
        write(&k, "two");
    }
    let (origin, incarnation) = {
        let c = store.connection.lock().unwrap();
        c.query_row(
            "SELECT origin_id,incarnation FROM sync_origins WHERE status='active'",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .unwrap()
    };
    Anchor {
        origin,
        incarnation,
        seq: 1,
        hash: hash_at(&store, 1),
    }
    .write(&disk.anchor())
    .unwrap();
    drop(store);
    let store = disk.reopen();
    let k = activate(&disk, &store);
    assert!(k.incarnation_continued());
    write(&k, "three");
    assert_eq!(incarnations(&store).len(), 1);
    assert_eq!(
        bundles(&store).into_iter().map(|b| b.1).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn a03_a_restored_older_database_is_detected_and_rotates() {
    let (disk, store) = Disk::new();
    {
        let k = activate(&disk, &store);
        write(&k, "one");
    }
    drop(store);
    copy(&disk.db(), &disk.backup());
    let store = disk.reopen();
    let old_incarnation = incarnations(&store)[0].0.clone();
    {
        let k = activate(&disk, &store);
        assert!(k.incarnation_continued());
        write(&k, "two");
        write(&k, "three");
    }
    drop(store);
    // Restore the backup: the database is now BEHIND the anchor (seq 1 < 3).
    copy(&disk.backup(), &disk.db());
    let store = disk.reopen();
    let k = activate(&disk, &store);
    assert!(!k.incarnation_continued(), "rollback must rotate");
    let all = incarnations(&store);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0], (old_incarnation, "sealed".to_string()));
    assert_eq!(all[1].1, "active");
    // The new incarnation starts at 1 and the anchor now follows it.
    write(&k, "after restore");
    let last = bundles(&store).pop().unwrap();
    assert_eq!((last.0.as_str(), last.1), (all[1].0.as_str(), 1));
    assert_eq!(Anchor::read(&disk.anchor()).unwrap().incarnation, all[1].0);
}

#[test]
fn a04_a_missing_or_damaged_anchor_rotates_never_continues() {
    for damage in ["delete", "garbage", "wrong-hash", "wrong-incarnation"] {
        let (disk, store) = Disk::new();
        {
            let k = activate(&disk, &store);
            write(&k, "one");
        }
        let good = Anchor::read(&disk.anchor()).unwrap();
        match damage {
            "delete" => std::fs::remove_file(disk.anchor()).unwrap(),
            "garbage" => std::fs::write(disk.anchor(), "not an anchor").unwrap(),
            "wrong-hash" => Anchor {
                hash: [7; 32],
                ..good.clone()
            }
            .write(&disk.anchor())
            .unwrap(),
            _ => Anchor {
                incarnation: uuid::Uuid::new_v4().to_string(),
                ..good.clone()
            }
            .write(&disk.anchor())
            .unwrap(),
        }
        drop(store);
        let store = disk.reopen();
        let k = activate(&disk, &store);
        assert!(!k.incarnation_continued(), "{damage} must rotate");
        assert_eq!(incarnations(&store).len(), 2, "{damage}");
        assert_eq!(incarnations(&store)[0].1, "sealed", "{damage}");
    }
}

#[test]
fn a05_the_default_activation_still_rotates_every_time() {
    // The existing, anchor-free activation keeps its original contract (k02).
    let (_disk, store) = Disk::new();
    drop(JournalKernel::activate(&store).unwrap());
    drop(JournalKernel::activate(&store).unwrap());
    assert_eq!(incarnations(&store).len(), 2);
}
