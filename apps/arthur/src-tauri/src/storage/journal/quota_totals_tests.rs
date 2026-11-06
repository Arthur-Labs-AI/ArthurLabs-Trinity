//! The journal quota used to re-scan seven tables on every write (linear in the log).
//! It now reads `sync_quota`, a singleton kept exact by triggers in the SAME transaction
//! as each row change, so a rollback undoes it and nothing needs invalidating.
//!
//! The trigger SQL is generated from the live schema with the SAME size rules the old
//! scan used, and committed in `m05_v10.sql`. Two guards keep that honest:
//! * `committed_trigger_sql_equals_the_generated_text` fails if a column is added to one of
//!   the seven tables without regenerating (`generate_quota_trigger_sql -- --ignored`);
//! * the differential tests compare the running totals with a full recount after real
//!   workloads, rollbacks and snapshot activity.
use super::storage::{check_quota_for_test, Fault, JournalKernel, Limits, Stage};
use super::storage_tests::upgrade;
use crate::storage::capture_store::{CaptureStore, CreateCaptureInput};
use rusqlite::Connection;

/// Tables counted by the quota, in the order the original scan used.
pub(super) const TABLES: [&str; 7] = [
    "sync_origins",
    "sync_local",
    "sync_bundles",
    "sync_commit_fences",
    "sync_entity_heads",
    "sync_snapshots",
    "sync_snapshot_rows",
];
const BEGIN: &str = "-- BEGIN GENERATED sync_quota triggers (see quota_totals_tests.rs)";
const END: &str = "-- END GENERATED sync_quota triggers";

fn columns(c: &Connection, table: &str) -> Vec<(String, String)> {
    let mut info = c.prepare(&format!("PRAGMA table_info({table})")).unwrap();
    info.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
/// Row size by the original rules: 8 bytes per non-null INTEGER, the byte length of the
/// text form of every other column, except the payload blobs counted separately.
fn terms(cols: &[(String, String)], row: &str) -> String {
    cols.iter()
        .filter(|(n, _)| !matches!(n.as_str(), "canonical_bytes" | "row_bytes"))
        .map(|(n, t)| {
            if t == "INTEGER" {
                format!("CASE WHEN {row}.{n} IS NULL THEN 0 ELSE 8 END")
            } else {
                format!("coalesce(length(CAST({row}.{n} AS BLOB)),0)")
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}
fn payload(cols: &[(String, String)], row: &str) -> Option<String> {
    cols.iter()
        .any(|(n, _)| n == "canonical_bytes")
        .then(|| format!("coalesce(length({row}.canonical_bytes),0)"))
}

/// The generated block, deterministic for a given schema.
pub(super) fn generate(c: &Connection) -> String {
    let mut out = String::new();
    out.push_str(BEGIN);
    out.push('\n');
    for table in TABLES {
        let cols = columns(c, table);
        let (new_t, old_t) = (terms(&cols, "NEW"), terms(&cols, "OLD"));
        let (new_p, old_p) = (payload(&cols, "NEW"), payload(&cols, "OLD"));
        let set = |meta: String, pay: Option<String>| {
            let mut s = format!("metadata=metadata{meta}");
            if let Some(p) = pay {
                s.push_str(&format!(",payload=payload{p}"));
            }
            s
        };
        let insert = set(
            format!("+({new_t})"),
            new_p.as_ref().map(|p| format!("+{p}")),
        );
        let update = set(
            format!("+({new_t})-({old_t})"),
            new_p
                .as_ref()
                .zip(old_p.as_ref())
                .map(|(n, o)| format!("+{n}-{o}")),
        );
        let delete = set(
            format!("-({old_t})"),
            old_p.as_ref().map(|o| format!("-{o}")),
        );
        for (suffix, event, set) in [
            ("ai", "INSERT", insert),
            ("au", "UPDATE", update),
            ("ad", "DELETE", delete),
        ] {
            out.push_str(&format!(
                "CREATE TRIGGER sync_quota_{table}_{suffix} AFTER {event} ON {table}\nBEGIN\n    UPDATE sync_quota SET {set} WHERE singleton=1;\nEND;\n"
            ));
        }
    }
    out.push_str(END);
    out.push('\n');
    out
}

/// Full recount with the original rules: (payload bytes, metadata bytes without reserve).
pub(super) fn recount(c: &Connection) -> (i64, i64) {
    let payload: i64 = c
        .query_row(
            "SELECT coalesce(sum(length(canonical_bytes)),0) FROM sync_bundles",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut metadata = 0;
    for table in TABLES {
        let cols = columns(c, table);
        let t = cols
            .iter()
            .filter(|(n, _)| !matches!(n.as_str(), "canonical_bytes" | "row_bytes"))
            .map(|(n, ty)| {
                if ty == "INTEGER" {
                    format!("CASE WHEN {n} IS NULL THEN 0 ELSE 8 END")
                } else {
                    format!("coalesce(length(CAST({n} AS BLOB)),0)")
                }
            })
            .collect::<Vec<_>>()
            .join("+");
        let n: i64 = c
            .query_row(
                &format!("SELECT coalesce(sum({t}),0) FROM {table}"),
                [],
                |r| r.get(0),
            )
            .unwrap();
        metadata += n;
    }
    (payload, metadata)
}
fn totals(c: &Connection) -> (i64, i64) {
    c.query_row(
        "SELECT payload,metadata FROM sync_quota WHERE singleton=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}
fn assert_exact(s: &CaptureStore, when: &str) {
    let c = s.connection.lock().unwrap();
    assert_eq!(totals(&c), recount(&c), "running totals drifted: {when}");
}

#[test]
#[ignore = "generator: prints the SQL block to paste into m05_v10.sql"]
fn generate_quota_trigger_sql() {
    let s = CaptureStore::open_in_memory().unwrap();
    upgrade(&s);
    let block = generate(&s.connection.lock().unwrap());
    match std::env::var("QUOTA_SQL_OUT") {
        Ok(path) => std::fs::write(path, block).unwrap(),
        Err(_) => print!("{block}"),
    }
}

#[test]
fn committed_trigger_sql_equals_the_generated_text() {
    let s = CaptureStore::open_in_memory().unwrap();
    upgrade(&s);
    let generated = generate(&s.connection.lock().unwrap());
    let sql = include_str!("../m05_v10.sql").replace("\r\n", "\n");
    let start = sql.find(BEGIN).expect("generated block present");
    let end = sql.find(END).expect("generated block end") + END.len() + 1;
    assert_eq!(&sql[start..end], generated);
}

fn capture(k: &JournalKernel<'_>, text: &str) {
    k.write(|w| {
        w.create_capture(CreateCaptureInput {
            source: "text".into(),
            content: text.into(),
            project_id: None,
        })
    })
    .unwrap();
}

#[test]
fn q1_totals_are_exact_after_real_workloads_rollbacks_and_snapshots() {
    let s = CaptureStore::open_in_memory().unwrap();
    upgrade(&s);
    assert_exact(&s, "empty");
    // Knowledge history: captures, objects, revisions, branches, selected edits.
    super::sync_fixtures::history_with_selected_edit(&s);
    assert_exact(&s, "after history");
    {
        let k = JournalKernel::activate(&s).unwrap();
        assert_exact(&s, "after a second activation (origin sealed and reopened)");
        for i in 0..40 {
            capture(&k, &format!("quota capture {i} — бележка {i}"));
        }
        assert_exact(&s, "after 40 captures");
        // A failed write rolls its quota changes back with everything else.
        let before = totals(&s.connection.lock().unwrap());
        for (n, stage) in [Stage::Domain, Stage::Bundle, Stage::Commit]
            .into_iter()
            .enumerate()
        {
            let r = k.write_fault(Fault::At(stage), |w| {
                w.create_capture(CreateCaptureInput {
                    source: "text".into(),
                    content: "never committed".into(),
                    project_id: None,
                })
            });
            assert!(r.is_err());
            assert_eq!(
                totals(&s.connection.lock().unwrap()),
                before,
                "fault stage #{n}"
            );
            assert_exact(&s, "after a rolled back write");
        }
        // Snapshot rows and snapshot metadata are counted too.
        super::sync_fixtures::snapshot(&s, "aaaaaaaa-1111-4111-8111-111111111111");
        assert_exact(&s, "after a snapshot");
    }
    // The payload and metadata limits still trip exactly as before.
    let c = s.connection.lock().unwrap();
    let (payload, _) = totals(&c);
    let tight = Limits {
        payload: payload as u64 - 1,
        ..Limits::candidate()
    };
    assert!(check_quota_for_test(&c, tight).is_err());
    let exact = Limits {
        payload: payload as u64,
        ..Limits::candidate()
    };
    assert!(check_quota_for_test(&c, exact).is_ok());
}

#[test]
fn c1_runtime_memory_does_not_grow_with_local_rows() {
    use crate::storage::knowledge_store::NewKnowledgeObject;
    // Pre-journal ("legacy") rows exist before the first activation.
    let s = CaptureStore::open_in_memory().unwrap();
    super::sync_fixtures::seed_legacy(&s);
    upgrade(&s);
    super::sync_fixtures::history_with_selected_edit(&s);
    let k = JournalKernel::activate(&s).unwrap();
    let before = k.foreign_len_for_test();
    for i in 0..60 {
        let cap = k
            .write(|w| {
                w.create_capture(CreateCaptureInput {
                    source: "text".into(),
                    content: format!("memory capture {i}"),
                    project_id: None,
                })
            })
            .unwrap();
        k.write(|w| {
            w.record_distillation(
                &cap.id,
                vec![NewKnowledgeObject {
                    kind: "idea".into(),
                    title: format!("Idea {i}"),
                    body: "body".into(),
                    source_start: 0,
                    source_end: 5,
                }],
            )
        })
        .unwrap();
    }
    // Hundreds of new records and heads later, the in-memory history is unchanged:
    // local creations, removals and heads live in the database now.
    assert_eq!(k.foreign_len_for_test(), before);
    assert!(k.derived_matches_history_for_test());
    let persisted = s.query_i64_for_test("SELECT count(*) FROM sync_records");
    assert!(
        persisted > 120,
        "records are persisted instead: {persisted}"
    );
}

#[test]
fn d1_persisted_records_and_removals_equal_the_in_memory_history() {
    use crate::storage::{knowledge_store::NewKnowledgeObject, relation_store::NewRelation};
    let s = CaptureStore::open_in_memory().unwrap();
    upgrade(&s);
    let k = JournalKernel::activate(&s).unwrap();
    assert!(k.derived_matches_history_for_test(), "empty");
    let mut objects = Vec::new();
    for i in 0..25 {
        let cap = k
            .write(|w| {
                w.create_capture(CreateCaptureInput {
                    source: "text".into(),
                    content: format!("derived {i}"),
                    project_id: None,
                })
            })
            .unwrap();
        let made = k
            .write(|w| {
                w.record_distillation(
                    &cap.id,
                    (0..2)
                        .map(|n| NewKnowledgeObject {
                            kind: "idea".into(),
                            title: format!("Idea {i}.{n}"),
                            body: "body".into(),
                            source_start: 0,
                            source_end: 5,
                        })
                        .collect(),
                )
            })
            .unwrap();
        objects.extend(made.into_iter().map(|o| o.id));
        if i % 5 == 0 {
            k.write(|w| w.create_project(&format!("Project {i}")))
                .unwrap();
        }
    }
    assert!(k.derived_matches_history_for_test(), "after creations");
    // Model relations can be removed again; the removal is a separate persisted fact.
    for pair in objects.windows(2).take(6) {
        k.write(|w| {
            w.create_relation(
                NewRelation {
                    kind: "extends".into(),
                    source_object_id: pair[0].clone(),
                    target_object_id: pair[1].clone(),
                },
                "model",
            )
        })
        .unwrap();
    }
    assert!(k.derived_matches_history_for_test(), "after relations");
    // A forced rollback leaves both exactly as they were.
    assert!(k
        .write_fault(Fault::At(Stage::Commit), |w| {
            w.create_capture(CreateCaptureInput {
                source: "text".into(),
                content: "never committed".into(),
                project_id: None,
            })
        })
        .is_err());
    assert!(k.derived_matches_history_for_test(), "after a rollback");
    // The persisted facts are immutable.
    let c = s.connection.lock().unwrap();
    for sql in [
        "UPDATE sync_records SET event_id=event_id",
        "DELETE FROM sync_records",
        "UPDATE sync_removed SET event_id=event_id",
        "DELETE FROM sync_removed",
    ] {
        // Empty tables never fire row triggers, so only assert on populated ones.
        let populated: i64 = c
            .query_row(
                &format!(
                    "SELECT count(*) FROM {}",
                    sql.split_whitespace()
                        .nth(if sql.starts_with("UPDATE") { 1 } else { 2 })
                        .unwrap()
                ),
                [],
                |r| r.get(0),
            )
            .unwrap();
        if populated > 0 {
            assert!(c.execute(sql, []).is_err(), "{sql}");
        }
    }
}

#[test]
fn e1_removals_are_persisted_and_recovery_from_the_log_agrees_with_the_tables() {
    use crate::storage::{knowledge_store::NewKnowledgeObject, relation_store::NewRelation};
    let s = CaptureStore::open_in_memory().unwrap();
    upgrade(&s);
    let relation = {
        let k = JournalKernel::activate(&s).unwrap();
        let cap = k
            .write(|w| {
                w.create_capture(CreateCaptureInput {
                    source: "text".into(),
                    content: "two ideas".into(),
                    project_id: None,
                })
            })
            .unwrap();
        let made = k
            .write(|w| {
                w.record_distillation(
                    &cap.id,
                    (0..2)
                        .map(|n| NewKnowledgeObject {
                            kind: "idea".into(),
                            title: format!("Idea {n}"),
                            body: "body".into(),
                            source_start: 0,
                            source_end: 3,
                        })
                        .collect(),
                )
            })
            .unwrap();
        k.write(|w| {
            w.create_relation(
                NewRelation {
                    kind: "extends".into(),
                    source_object_id: made[0].id.clone(),
                    target_object_id: made[1].id.clone(),
                },
                "model",
            )
        })
        .unwrap()
        .id
    };
    super::sync_fixtures::remove_model(&s, &relation);
    let removed = s.query_i64_for_test("SELECT count(*) FROM sync_removed");
    assert_eq!(removed, 1, "the removal is a persisted fact");
    // A freshly activated kernel rebuilds its history from the LOG; it must agree
    // with what the finalizer persisted.
    let k = JournalKernel::activate(&s).unwrap();
    assert!(k.derived_matches_history_for_test());
}

/// A store with creations, edits and a model-relation removal, activated once.
fn tamper_fixture() -> CaptureStore {
    use crate::storage::{knowledge_store::NewKnowledgeObject, relation_store::NewRelation};
    let s = CaptureStore::open_in_memory().unwrap();
    upgrade(&s);
    let relation = {
        let k = JournalKernel::activate(&s).unwrap();
        let cap = k
            .write(|w| {
                w.create_capture(CreateCaptureInput {
                    source: "text".into(),
                    content: "tamper".into(),
                    project_id: None,
                })
            })
            .unwrap();
        let made = k
            .write(|w| {
                w.record_distillation(
                    &cap.id,
                    (0..2)
                        .map(|n| NewKnowledgeObject {
                            kind: "idea".into(),
                            title: format!("Idea {n}"),
                            body: "body".into(),
                            source_start: 0,
                            source_end: 3,
                        })
                        .collect(),
                )
            })
            .unwrap();
        k.write(|w| {
            w.create_relation(
                NewRelation {
                    kind: "extends".into(),
                    source_object_id: made[0].id.clone(),
                    target_object_id: made[1].id.clone(),
                },
                "model",
            )
        })
        .unwrap()
        .id
    };
    super::sync_fixtures::remove_model(&s, &relation);
    s
}

#[test]
fn f1_activation_refuses_every_kind_of_tampered_derived_state() {
    // Sanity: the untouched fixture activates.
    assert!(JournalKernel::activate(&tamper_fixture()).is_ok());
    let cases: [(&str, &[&str]); 7] = [
        (
            "a persisted creation is deleted",
            &[
                "DROP TRIGGER sync_records_no_delete",
                "DELETE FROM sync_records WHERE rowid=(SELECT min(rowid) FROM sync_records)",
            ],
        ),
        (
            "a creation is attributed to another event",
            &[
                "DROP TRIGGER sync_records_no_update",
                "UPDATE sync_records SET event_id=(SELECT event_id FROM sync_bundles ORDER BY rowid DESC LIMIT 1) WHERE rowid=(SELECT min(rowid) FROM sync_records) AND event_id<>(SELECT event_id FROM sync_bundles ORDER BY rowid DESC LIMIT 1)",
            ],
        ),
        (
            "an invented creation is added",
            &["INSERT INTO sync_records(entity_kind,entity_key,event_id) VALUES('captures','[\"00000000-0000-4000-8000-000000000000\"]',(SELECT event_id FROM sync_bundles LIMIT 1))"],
        ),
        (
            "a persisted removal is deleted",
            &[
                "DROP TRIGGER sync_removed_no_delete",
                "DELETE FROM sync_removed",
            ],
        ),
        (
            "an invented removal is added",
            &["INSERT INTO sync_removed(entity_kind,entity_key,event_id) VALUES('relations','[\"00000000-0000-4000-8000-000000000000\"]',(SELECT event_id FROM sync_bundles LIMIT 1))"],
        ),
        (
            "a facet head hash is altered",
            &["UPDATE sync_entity_heads SET state_hash=zeroblob(32) WHERE rowid=(SELECT min(rowid) FROM sync_entity_heads)"],
        ),
        (
            "a facet head is deleted",
            &["DELETE FROM sync_entity_heads WHERE rowid=(SELECT min(rowid) FROM sync_entity_heads)"],
        ),
    ];
    for (name, statements) in cases {
        let s = tamper_fixture();
        {
            let c = s.connection.lock().unwrap();
            for sql in statements {
                c.execute_batch(sql)
                    .unwrap_or_else(|e| panic!("{name}: setup failed: {e} ({sql})"));
            }
        }
        assert!(
            JournalKernel::activate(&s).is_err(),
            "activation accepted tampering: {name}"
        );
    }
}
