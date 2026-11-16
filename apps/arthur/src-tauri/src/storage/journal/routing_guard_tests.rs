//! P5 guards: nothing may write the observed tables except through the choke point.
//!
//! Once the v10 observers are installed, a write outside a journal context aborts. These tests
//! pin where write SQL may live, so a new unrouted writer fails here (in review) instead of
//! failing for users:
//! * write statements on the 12 observed tables appear only in reviewed helper functions that
//!   take a connection from their caller (the callers are routed and tested one by one);
//! * the only direct transactions in the store files are `set_active_project` (local state, not
//!   an observed table) and the plain fallbacks of the two review entry points, each of which
//!   first tries the journaled path;
//! * no other source file writes those tables.
//!
//! The dynamic counterpart is `p5_public_api_on_a_journaled_v10_store_matches_v9...` in
//! `writer_tests.rs`, which runs every routed public writer on a journaled v10 store.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TABLES: [&str; 12] = [
    "projects",
    "captures",
    "distillation_runs",
    "knowledge_objects",
    "object_sources",
    "thought_revisions",
    "revision_parents",
    "relations",
    "identity_decisions",
    "revision_evidence",
    "pending_claims",
    "revision_proposals",
];
const STORES: [&str; 9] = [
    "project_store",
    "capture_store",
    "evidence_store",
    "identity_store",
    "integration_store",
    "knowledge_store",
    "lineage_store",
    "proposal_store",
    "relation_store",
];

fn storage_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/storage")
}

/// Source text before the test module, with CRLF normalized.
fn production_text(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    // Only the test MODULE ends the production code; test-only helper items can sit earlier.
    match text.find(
        "#[cfg(test)]
mod ",
    ) {
        Some(cut) => text[..cut].to_string(),
        None => text,
    }
}

fn boundary_after(line: &str, at: usize) -> bool {
    line[at..]
        .chars()
        .next()
        .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
}

/// True when the line holds SQL text that writes one of the observed tables.
fn writes_observed_table(line: &str) -> bool {
    TABLES.iter().any(|table| {
        ["INSERT INTO ", "UPDATE ", "DELETE FROM ", " INTO "]
            .iter()
            .any(|verb| {
                let needle = format!("{verb}{table}");
                line.match_indices(&needle).any(|(i, _)| {
                    boundary_after(line, i + needle.len())
                        && (*verb != " INTO " || line.contains("INSERT OR"))
                })
            })
    })
}

fn fn_name(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("pub(super) fn ")
        .or_else(|| trimmed.strip_prefix("pub(crate) fn "))
        .or_else(|| trimmed.strip_prefix("pub fn "))
        .or_else(|| trimmed.strip_prefix("fn "))?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// Enclosing function name for every line matching `hit`.
fn by_function(text: &str, hit: impl Fn(&str) -> bool) -> Vec<String> {
    let mut current = String::from("<module>");
    let mut found = Vec::new();
    for line in text.lines() {
        if let Some(name) = fn_name(line) {
            current = name;
        }
        if hit(line) && !found.contains(&current) {
            found.push(current.clone());
        }
    }
    found.sort();
    found
}

fn expected(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(file, fns)| {
            (
                (*file).to_string(),
                fns.iter().map(|f| (*f).to_string()).collect(),
            )
        })
        .collect()
}

#[test]
fn write_sql_on_observed_tables_lives_only_in_reviewed_connection_helpers() {
    let mut actual = BTreeMap::new();
    for store in STORES {
        let text = production_text(&storage_dir().join(format!("{store}.rs")));
        let fns = by_function(&text, writes_observed_table);
        if !fns.is_empty() {
            actual.insert(store.to_string(), fns);
        }
    }
    let reviewed = expected(&[
        (
            "project_store",
            &[
                "archive_project_in",
                "create_project_row",
                "move_capture_in",
                "move_knowledge_object_in",
                "rename_project_in",
                "restore_project_in",
            ],
        ),
        ("capture_store", &["insert_capture_in"]),
        ("evidence_store", &["attach_revision_evidence_in"]),
        (
            "identity_store",
            &[
                "accept_pending_claim_hooked_in",
                "insert_decision_in",
                "separate_pending_claim_hooked_in",
                "set_open_or_deferred",
                "stage_uncertain_claim_in",
            ],
        ),
        ("integration_store", &["apply_integration_in"]),
        (
            "knowledge_store",
            &["begin_distillation_in", "insert_object_in"],
        ),
        ("lineage_store", &["insert_revision"]),
        (
            "proposal_store",
            &[
                "close_proposal",
                "insert_proposal_in",
                "set_proposal_open_or_deferred",
            ],
        ),
        ("relation_store", &["insert_all"]),
    ]);
    assert_eq!(
        actual, reviewed,
        "a write statement on an observed table appeared in a new function: route its callers \
         through `journaled_write` (or a `journaled_*` adapter), test them, then list it here"
    );
}

#[test]
fn direct_transactions_in_the_store_files_are_reviewed_and_the_review_paths_try_the_journal() {
    let mut actual = BTreeMap::new();
    for store in STORES {
        let text = production_text(&storage_dir().join(format!("{store}.rs")));
        let fns = by_function(&text, |l| {
            l.contains(".transaction(")
                || l.contains("transaction_with_behavior(")
                || l.contains("unchecked_transaction(")
        });
        if !fns.is_empty() {
            actual.insert(store.to_string(), fns);
        }
    }
    assert_eq!(
        actual,
        expected(&[
            ("project_store", &["set_active_project"]),
            (
                "proposal_store",
                &["resolve_unresolved_claim", "review_revision_proposal"]
            ),
        ]),
        "a store opened its own transaction: use `journaled_write` instead"
    );
    // The two plain fallbacks are only reached when the journal is off.
    let proposals = production_text(&storage_dir().join("proposal_store.rs"));
    for name in ["review_revision_proposal", "resolve_unresolved_claim"] {
        let start = proposals.find(&format!("pub fn {name}")).unwrap();
        let body = &proposals[start..];
        let end = body.find("\n    }\n").unwrap();
        assert!(
            body[..end].contains("self.journaled_"),
            "{name} must try the journaled path first"
        );
    }
    // `set_active_project` writes `active_project`, which is local state and not observed.
    assert!(!TABLES.contains(&"active_project"));
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_other_source_file_writes_the_observed_tables() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&src, &mut files);
    let mut offenders = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let allowed = STORES.iter().any(|s| name == format!("{s}.rs"))
            || name == "migrations.rs"
            || rel.starts_with("storage/journal/")
            || name.contains("test")
            || name.contains("_lab")
            || name.contains("fixtures")
            // Android instrumentation is test-only (it refuses to compile in release builds).
            || name.contains("instrumentation");
        if allowed {
            continue;
        }
        let text = production_text(&path);
        if text.lines().any(writes_observed_table) {
            offenders.push(rel);
        }
    }
    assert!(
        offenders.is_empty(),
        "these files write observed tables outside the reviewed stores: {offenders:?}"
    );
}
