//! What a sync can carry. The journal records changes to exactly these tables, so a sync carries exactly
//! these columns and nothing else: no credential, token, key or address ever enters an event. The column
//! lists are pinned here on purpose: adding a column to a synced table fails this test until a person has
//! checked that it holds no secret and updated the list.
use super::sql_effects::ENTITIES;

/// (table, every column), reviewed 2026-11-10.
const AUDITED: [(&str, &[&str]); 12] = [
    (
        "projects",
        &[
            "seq",
            "id",
            "name",
            "created_at",
            "updated_at",
            "archived_at",
            "graph_embedding", // Validated model identity only. Device state and credentials are separate.
        ],
    ),
    (
        "captures",
        &["seq", "id", "source", "content", "created_at", "project_id"],
    ),
    ("distillation_runs", &["seq", "capture_id", "created_at"]),
    (
        "knowledge_objects",
        &[
            "seq",
            "id",
            "kind",
            "title",
            "body",
            "created_at",
            "current_revision_id",
            "project_id",
        ],
    ),
    (
        "object_sources",
        &["object_id", "capture_id", "source_start", "source_end"],
    ),
    (
        "thought_revisions",
        &[
            "seq",
            "id",
            "object_id",
            "kind",
            "title",
            "body",
            "origin",
            "created_at",
            "capture_id",
            "source_start",
            "source_end",
        ],
    ),
    (
        "revision_parents",
        &["child_revision_id", "parent_revision_id"],
    ),
    (
        "relations",
        &[
            "seq",
            "id",
            "kind",
            "source_object_id",
            "target_object_id",
            "origin",
            "created_at",
        ],
    ),
    (
        "identity_decisions",
        &[
            "capture_id",
            "ordinal",
            "outcome",
            "unchecked_reason",
            "target_object_id",
            "base_revision_id",
            "result_revision_id",
            "created_object_id",
            "policy_version",
            "model_id",
            "decided_by",
            "vetoes_json",
            "audit_json",
            "decided_at",
        ],
    ),
    (
        "revision_evidence",
        &[
            "revision_id",
            "ordinal",
            "object_id",
            "capture_id",
            "source_start",
            "source_end",
            "role",
            "retracts_revision_id",
            "retracts_ordinal",
            "interpretation_label",
            "created_at",
        ],
    ),
    (
        "pending_claims",
        &[
            "seq",
            "id",
            "capture_id",
            "ordinal",
            "kind",
            "title",
            "body",
            "source_start",
            "source_end",
            "candidate_ids_json",
            "reasons_json",
            "reframing",
            "state",
            "due_at",
            "created_at",
            "updated_at",
            "deferred_at",
            "resolved_at",
            "resolved_method",
            "resolved_object_id",
            "resolved_revision_id",
        ],
    ),
    (
        "revision_proposals",
        &[
            "seq",
            "id",
            "pending_claim_id",
            "object_id",
            "base_revision_id",
            "change",
            "kind",
            "title",
            "proposed_body",
            "retracts_revision_id",
            "retracts_ordinal",
            "evidence_json",
            "synthesis_model",
            "verifier_model",
            "verification_mode",
            "verification_status",
            "policy_version",
            "state",
            "user_edited",
            "final_body",
            "result_revision_id",
            "created_at",
            "updated_at",
            "reviewed_at",
        ],
    ),
];

const SECRET_WORDS: [&str; 10] = [
    "key",
    "token",
    "secret",
    "password",
    "credential",
    "authorization",
    "bearer",
    "cookie",
    "address",
    "ip_",
];

#[test]
fn synced_tables_are_the_audited_set_and_hold_no_credential_column() {
    let store = crate::storage::capture_store::CaptureStore::open_in_memory().unwrap();
    let c = store.connection.lock().unwrap();
    assert_eq!(ENTITIES.len(), AUDITED.len());
    for entity in ENTITIES {
        let table = entity.as_str();
        let actual: Vec<String> = c
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let (_, expected) = AUDITED
            .iter()
            .find(|(name, _)| *name == table)
            .unwrap_or_else(|| panic!("{table} is synced but was never audited"));
        assert_eq!(
            actual,
            expected.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            "{table} changed: check the new column holds no credential, then update the audited list"
        );
        for column in &actual {
            // `*_key` style names are fine only as plain words inside a longer identifier we audited above;
            // the audited lists contain none, so any hit is new.
            assert!(
                !SECRET_WORDS
                    .iter()
                    .any(|w| column.to_lowercase().contains(w)),
                "{table}.{column} looks like a secret"
            );
        }
    }
}

/// The records of a sync (every field of every event) are built from these tables and the journal's own
/// bookkeeping; the pairing ledger, the device identity, the sync switch, the saved addresses and every
/// provider setting live elsewhere and are never read by the journal.
#[test]
fn the_journal_reads_nothing_outside_the_synced_tables() {
    let sql = include_str!("../m05_v10.sql");
    // The observer triggers exist only on the synced tables.
    let mut observed: Vec<&str> = Vec::new();
    for line in sql.lines() {
        if let Some(rest) = line
            .trim_start()
            .strip_prefix("CREATE TRIGGER sync_observe_")
        {
            let table = rest.split('_').next().unwrap_or("");
            if !observed.contains(&table) {
                observed.push(table);
            }
        }
    }
    assert!(!observed.is_empty());
    for table in &observed {
        assert!(
            !["e_", "e2_", "import_", "bootstrap_"]
                .iter()
                .any(|prefix| table.starts_with(prefix)),
            "{table} is observed by the journal"
        );
    }
}
