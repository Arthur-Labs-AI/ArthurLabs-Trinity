//! The 36 observer triggers (12 entities x insert/update/delete) are identical except for
//! the table name, the key columns and the column list. They are generated from the live
//! table definitions plus the key list below and committed in `m05_v10.sql`.
//!
//! * `committed_observer_sql_equals_the_generated_text` fails if a column is added to one
//!   of the twelve tables, or a key changes, without regenerating
//!   (`generate_observer_trigger_sql -- --ignored`, output path in `OBSERVER_SQL_OUT`);
//! * `every_observed_table_is_in_the_entity_catalog` ties the key list to the codec's
//!   entity catalog so a new replicated entity cannot be forgotten.
use super::storage_tests::upgrade;
use crate::storage::capture_store::CaptureStore;
use rusqlite::Connection;

/// Observed tables and their key expressions (`{r}` is NEW or OLD), in schema order.
const ENTITIES: [(&str, &[&str]); 12] = [
    ("projects", &["{r}.id"]),
    ("captures", &["{r}.id"]),
    ("distillation_runs", &["{r}.capture_id"]),
    ("knowledge_objects", &["{r}.id"]),
    ("object_sources", &["{r}.object_id"]),
    ("thought_revisions", &["{r}.id"]),
    (
        "revision_parents",
        &["{r}.child_revision_id", "{r}.parent_revision_id"],
    ),
    ("relations", &["{r}.id"]),
    (
        "identity_decisions",
        &["{r}.capture_id", "CAST({r}.ordinal AS TEXT)"],
    ),
    (
        "revision_evidence",
        &["{r}.revision_id", "CAST({r}.ordinal AS TEXT)"],
    ),
    ("pending_claims", &["{r}.id"]),
    ("revision_proposals", &["{r}.id"]),
];
const BEGIN: &str = "-- BEGIN GENERATED sync_observe triggers (see observer_triggers_tests.rs)";
const END: &str = "-- END GENERATED sync_observe triggers";

/// Shared prologue: the write must happen inside an open, unsealed journal context.
const PROLOGUE: &str = "    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sync_write_context c
        JOIN sync_local l ON l.singleton=1
        JOIN sync_origins o ON o.origin_id=l.origin_id AND o.incarnation=l.active_incarnation
        WHERE c.singleton=1 AND o.status='active'
          AND NOT EXISTS(SELECT 1 FROM sync_bundles b WHERE b.event_id=c.event_id)
    ) THEN RAISE(ABORT,'journal context missing or already sealed') END;
    INSERT INTO sync_commit_fences(event_id)
        SELECT event_id FROM sync_write_context WHERE singleton=1
        ON CONFLICT(event_id) DO NOTHING;
";
/// Shared epilogue: count the effect and its staged bytes.
const EPILOGUE: &str = "    UPDATE sync_write_context
       SET effect_count=effect_count+1,
           staged_bytes=staged_bytes+(SELECT
               coalesce(length(CAST(before_json AS BLOB)),0)+coalesce(length(CAST(after_json AS BLOB)),0)
               FROM sync_effects ORDER BY effect_no DESC LIMIT 1)
     WHERE singleton=1;
END;
";

fn columns(c: &Connection, table: &str) -> Vec<String> {
    let mut info = c.prepare(&format!("PRAGMA table_info({table})")).unwrap();
    let all: Vec<String> = info
        .query_map([], |r| r.get::<_, String>(1))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    // `seq` is the local insertion order, never replicated.
    all.into_iter().filter(|n| n != "seq").collect()
}

fn object(cols: &[String], row: &str) -> String {
    let fields: Vec<String> = cols.iter().map(|c| format!("'{c}',{row}.{c}")).collect();
    format!("json_object({})", fields.join(","))
}

fn trigger(table: &str, event: &str, when: &str, key: &str, before: &str, after: &str) -> String {
    let verb = event.to_uppercase();
    format!(
        "CREATE TRIGGER sync_observe_{table}_{event} AFTER {verb} ON {table}\n{when}BEGIN\n{PROLOGUE}    INSERT INTO sync_effects(event_id,entity_kind,entity_key,before_json,after_json)\n        SELECT event_id,'{table}',{key},{before},\n               {after}\n        FROM sync_write_context WHERE singleton=1;\n{EPILOGUE}"
    )
}

/// The generated block, deterministic for a given schema.
pub(super) fn generate(c: &Connection) -> String {
    let mut triggers = Vec::new();
    for (table, keys) in ENTITIES {
        let cols = columns(c, table);
        let key = |row: &str| {
            let parts: Vec<String> = keys.iter().map(|k| k.replace("{r}", row)).collect();
            format!("json_array({})", parts.join(","))
        };
        let unchanged: Vec<String> = cols.iter().map(|n| format!("OLD.{n} IS NEW.{n}")).collect();
        let when = format!("WHEN NOT ({})\n", unchanged.join(" AND "));
        let (old, new) = (object(&cols, "OLD"), object(&cols, "NEW"));
        triggers.push(trigger(table, "insert", "", &key("NEW"), "NULL", &new));
        triggers.push(trigger(table, "update", &when, &key("NEW"), &old, &new));
        triggers.push(trigger(table, "delete", "", &key("OLD"), &old, "NULL"));
    }
    format!("{BEGIN}\n{}{END}\n", triggers.join("\n"))
}

#[test]
#[ignore = "generator: writes the SQL block to paste into m05_v10.sql"]
fn generate_observer_trigger_sql() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    upgrade(&s);
    let block = generate(&s.connection.lock().unwrap());
    match std::env::var("OBSERVER_SQL_OUT") {
        Ok(path) => std::fs::write(path, block).unwrap(),
        Err(_) => print!("{block}"),
    }
}

#[test]
fn committed_observer_sql_equals_the_generated_text() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    upgrade(&s);
    let generated = generate(&s.connection.lock().unwrap());
    let sql = include_str!("../m05_v10.sql").replace("\r\n", "\n");
    let start = sql.find(BEGIN).expect("generated block present");
    let end = sql.find(END).expect("generated block end") + END.len() + 1;
    assert_eq!(&sql[start..end], generated);
}

#[test]
fn every_observed_table_is_in_the_entity_catalog() {
    use super::codec::EntityKind;
    let catalog: Vec<&str> = [
        EntityKind::Projects,
        EntityKind::Captures,
        EntityKind::DistillationRuns,
        EntityKind::KnowledgeObjects,
        EntityKind::ObjectSources,
        EntityKind::ThoughtRevisions,
        EntityKind::RevisionParents,
        EntityKind::Relations,
        EntityKind::IdentityDecisions,
        EntityKind::RevisionEvidence,
        EntityKind::PendingClaims,
        EntityKind::RevisionProposals,
    ]
    .iter()
    .map(|e| e.as_str())
    .collect();
    let observed: Vec<&str> = ENTITIES.iter().map(|(t, _)| *t).collect();
    assert_eq!(observed, catalog);
}
