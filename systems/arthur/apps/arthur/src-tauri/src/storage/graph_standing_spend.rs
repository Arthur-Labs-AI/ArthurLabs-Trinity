//! Durable spend authority for the non-resetting P6-A development authorization (test harness only).
//!
//! The provider-side harness supplies primitive values and maps `StandingError` onto its own failures;
//! all SQLite stays here.
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};

/// Why the standing ledger refused or could not be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StandingError {
    Budget,
    NotConfigured,
    Permission,
    Unavailable,
}

/// The measured bound of one provider attempt, as primitives.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AttemptBound {
    pub provider: &'static str,
    pub model: &'static str,
    pub input: u64,
    pub output: Option<u64>,
    pub input_rate: u64,
    pub output_rate: u64,
}

pub(crate) const AUTHORIZED: u64 = 5_000_000;
const RUN_MAX: u64 = 1_000_000;

pub(crate) struct StandingRun {
    connection: Connection,
    id: String,
}

pub(crate) fn location() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("home directory"))
        .join("Library/Application Support/Arthur CG2 P6-A/standing-v1")
}

fn connection(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA fullfsync=ON;")?;
    Ok(db)
}

fn initialize(root: &Path) {
    assert!(root.is_absolute());
    fs::DirBuilder::new()
        .mode(0o700)
        .create(root)
        .expect("new standing authorization directory");
    let path = root.join("spend.sqlite");
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    let db = connection(&path).unwrap();
    db.execute_batch("
        BEGIN IMMEDIATE;
        CREATE TABLE authorization (id INTEGER PRIMARY KEY CHECK(id=1), ceiling INTEGER NOT NULL CHECK(ceiling=5000000)) STRICT;
        INSERT INTO authorization VALUES (1,5000000);
        CREATE TABLE runs (id TEXT PRIMARY KEY, material TEXT NOT NULL UNIQUE,
            ceiling INTEGER NOT NULL CHECK(ceiling BETWEEN 1 AND 1000000),
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;
        CREATE TABLE attempts (
            run TEXT NOT NULL REFERENCES runs(id), number INTEGER NOT NULL, request TEXT NOT NULL,
            scope TEXT NOT NULL, stage TEXT NOT NULL, provider TEXT NOT NULL, model TEXT NOT NULL,
            input_bound INTEGER NOT NULL, output_bound INTEGER, input_rate INTEGER NOT NULL, output_rate INTEGER NOT NULL,
            reserved INTEGER NOT NULL CHECK(reserved>0), charged INTEGER CHECK(charged BETWEEN 0 AND reserved),
            input_tokens INTEGER, output_tokens INTEGER, diagnostic TEXT,
            PRIMARY KEY(run,number), UNIQUE(run,request)
        ) STRICT;
        CREATE UNIQUE INDEX one_outstanding ON attempts((1)) WHERE charged IS NULL;
        COMMIT;").unwrap();
    File::open(root).unwrap().sync_all().unwrap();
    File::open(root.parent().unwrap())
        .unwrap()
        .sync_all()
        .unwrap();
}

fn read_amount(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<u64> {
    u64::try_from(row.get::<_, i64>(column)?).map_err(|_| rusqlite::Error::InvalidQuery)
}

fn metered(value: Option<u64>) -> Option<i64> {
    value.and_then(|count| i64::try_from(count).ok())
}

impl StandingRun {
    pub(crate) fn open(
        root: &Path,
        id: &str,
        material: &str,
        ceiling: u64,
        scheduled: u64,
    ) -> Result<Self, StandingError> {
        if ceiling == 0 || ceiling > RUN_MAX || scheduled == 0 || scheduled > ceiling {
            return Err(StandingError::Budget);
        }
        let path = root.join("spend.sqlite");
        let metadata =
            fs::symlink_metadata(path.as_path()).map_err(|_| StandingError::NotConfigured)?;
        if !metadata.is_file() || metadata.mode() & 0o077 != 0 {
            return Err(StandingError::Permission);
        }
        let mut db = connection(&path).map_err(|_| StandingError::Unavailable)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| StandingError::Unavailable)?;
        let global: u64 = tx
            .query_row("SELECT ceiling FROM authorization WHERE id=1", [], |r| {
                read_amount(r, 0)
            })
            .map_err(|_| StandingError::NotConfigured)?;
        let (used, outstanding): (u64, bool) = tx.query_row(
            "SELECT coalesce(sum(coalesce(charged,reserved)),0), count(*) FILTER (WHERE charged IS NULL)>0 FROM attempts",
            [], |r| Ok((read_amount(r,0)?,r.get(1)?))).map_err(|_| StandingError::Unavailable)?;
        if global != AUTHORIZED || outstanding || scheduled > global.saturating_sub(used) {
            return Err(StandingError::Budget);
        }
        tx.execute(
            "INSERT INTO runs (id,material,ceiling) VALUES (?1,?2,?3)",
            params![id, material, ceiling as i64],
        )
        .map_err(|_| StandingError::Budget)?;
        tx.commit().map_err(|_| StandingError::Unavailable)?;
        Ok(Self {
            connection: db,
            id: id.into(),
        })
    }

    pub(crate) fn reserve(
        &mut self,
        number: u64,
        id: &str,
        scope: &str,
        stage: &str,
        bound: &AttemptBound,
        amount: u64,
    ) -> Result<(), StandingError> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| StandingError::Unavailable)?;
        let (global, run, outstanding, global_limit, run_limit): (u64, u64, bool, u64, u64) = tx
            .query_row(
                "SELECT coalesce(sum(coalesce(charged,reserved)),0),
                    coalesce(sum(CASE WHEN run=?1 THEN coalesce(charged,reserved) ELSE 0 END),0),
                    count(*) FILTER(WHERE charged IS NULL)>0,
                    (SELECT ceiling FROM authorization WHERE id=1),
                    (SELECT ceiling FROM runs WHERE id=?1) FROM attempts",
                [&self.id],
                |r| {
                    Ok((
                        read_amount(r, 0)?,
                        read_amount(r, 1)?,
                        r.get(2)?,
                        read_amount(r, 3)?,
                        read_amount(r, 4)?,
                    ))
                },
            )
            .map_err(|_| StandingError::Unavailable)?;
        if outstanding
            || global_limit != AUTHORIZED
            || run_limit > RUN_MAX
            || amount > global_limit.saturating_sub(global)
            || amount > run_limit.saturating_sub(run)
        {
            return Err(StandingError::Budget);
        }
        tx.execute("INSERT INTO attempts VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,NULL,NULL,NULL,NULL)",
            params![self.id,number as i64,id,scope,stage,bound.provider,bound.model,bound.input as i64,metered(bound.output),bound.input_rate as i64,bound.output_rate as i64,amount as i64])
            .map_err(|_| StandingError::Unavailable)?;
        tx.commit().map_err(|_| StandingError::Unavailable)
    }

    pub(crate) fn observe(
        &mut self,
        number: u64,
        input: Option<u64>,
        output: Option<u64>,
        charge: Option<u64>,
        diagnostic: Option<&str>,
    ) {
        let changed = self
            .connection
            .execute(
                "UPDATE attempts SET charged=?1,input_tokens=?2,output_tokens=?3,diagnostic=?4
             WHERE run=?5 AND number=?6 AND charged IS NULL",
                params![
                    metered(charge),
                    metered(input),
                    metered(output),
                    diagnostic,
                    self.id,
                    number as i64
                ],
            )
            .expect("durable standing reconciliation");
        assert_eq!(changed, 1);
    }
}

#[test]
#[ignore = "initialize the new authorized $5 ledger once; never reset"]
fn initialize_p6a_standing_spend() {
    assert_eq!(
        std::env::var("ARTHUR_CG2_STANDING").as_deref(),
        Ok("p6a-standing-5-usd-v1")
    );
    let root = location();
    let parent = root.parent().unwrap();
    if !parent.exists() {
        fs::DirBuilder::new().mode(0o700).create(parent).unwrap();
    }
    initialize(&root);
}

#[test]
fn shared_ledger_denies_concurrency_unknown_and_both_limits_after_reopening() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("standing");
    initialize(&root);
    let bound = AttemptBound {
        provider: "fixture",
        model: "fixture",
        input: 1,
        output: Some(0),
        input_rate: 1,
        output_rate: 0,
    };
    for i in 0..4 {
        let mut run = StandingRun::open(
            &root,
            &format!("run{i}"),
            &format!("policy{i}"),
            1_000_000,
            1_000_000,
        )
        .unwrap();
        run.reserve(1, "first", "scope", "fixture", &bound, 1_000_000)
            .unwrap();
        assert!(StandingRun::open(&root, "other", "other", 1, 1).is_err());
        run.observe(1, Some(1), Some(0), Some(1_000_000), None);
        assert!(run
            .reserve(2, "second", "scope", "fixture", &bound, 1)
            .is_err());
    }
    assert!(StandingRun::open(&root, "same", "policy0", 1, 1).is_err());
    let mut last = StandingRun::open(&root, "last", "policy4", 1_000_000, 1_000_000).unwrap();
    last.reserve(1, "unknown", "scope", "fixture", &bound, 900_000)
        .unwrap();
    last.observe(1, None, None, None, Some("uncertain"));
    drop(last);
    assert!(StandingRun::open(&root, "no_retry", "policy5", 1, 1).is_err());
    let db = connection(&root.join("spend.sqlite")).unwrap();
    db.execute("UPDATE attempts SET charged=95000 WHERE run='last'", [])
        .unwrap();
    let mut next = StandingRun::open(&root, "next", "policy6", 1_000_000, 900_000).unwrap();
    assert!(next
        .reserve(1, "over", "scope", "fixture", &bound, 905_001)
        .is_err());
    next.reserve(1, "within", "scope", "fixture", &bound, 905_000)
        .unwrap();
    next.observe(1, Some(1), Some(0), Some(905_000), None);
    assert!(StandingRun::open(&root, "exhausted", "policy7", 1, 1).is_err());
}
