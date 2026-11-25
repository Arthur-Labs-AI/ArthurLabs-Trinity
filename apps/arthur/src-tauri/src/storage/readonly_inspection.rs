//! Read-only SQLite inspection helpers for offline qualification and migration tests.
//!
//! Test harnesses outside `storage/` must not open SQLite themselves; they call these typed
//! functions. Every helper opens its file read-only except `vacuum_copy`, which reads the source
//! and writes only the new copy.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

fn read_only(db: &Path) -> Connection {
    Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

/// `(id, project id, title, body)` of every knowledge object, oldest first.
pub(crate) fn knowledge_objects(db: &Path) -> Vec<(String, String, String, String)> {
    let c = read_only(db);
    let mut q = c
        .prepare(
            "SELECT id, coalesce(project_id,''), title, body FROM knowledge_objects ORDER BY seq",
        )
        .unwrap();
    q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect()
}

/// Whether the project has the stage-one verification permission enabled for the provider.
pub(crate) fn verification_permission_enabled(db: &Path, project: &str, provider: &str) -> bool {
    read_only(db)
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM cg2_verification_permissions WHERE project_id=?1 AND provider=?2 AND enabled=1)",
            [project, provider],
            |row| row.get(0),
        )
        .unwrap()
}

/// Whether the project has the semantic permission for the provider and stage enabled.
pub(crate) fn semantic_permission_enabled(
    db: &Path,
    project: &str,
    provider: &str,
    stage: &str,
) -> bool {
    read_only(db)
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM cg2_semantic_permissions WHERE project_id=?1 AND provider=?2 AND stage=?3 AND enabled=1)",
            [project, provider, stage],
            |row| row.get(0),
        )
        .unwrap()
}

pub(crate) fn project_id_by_name(db: &Path, name: &str) -> String {
    read_only(db)
        .query_row("SELECT id FROM projects WHERE name=?1", [name], |row| {
            row.get(0)
        })
        .unwrap()
}

pub(crate) fn user_version(db: &Path) -> i64 {
    read_only(db)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

pub(crate) fn integrity_check(db: &Path) -> String {
    read_only(db)
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap()
}

/// Rows reported by `PRAGMA foreign_key_check` (empty when the database is consistent).
pub(crate) fn foreign_key_violations(db: &Path) -> usize {
    let c = read_only(db);
    let mut q = c.prepare("PRAGMA foreign_key_check").unwrap();
    q.query_map([], |_| Ok(())).unwrap().count()
}

/// A consistent copy of `source` at `copy` (`VACUUM INTO`); the source is only read.
pub(crate) fn vacuum_copy(source: &Path, copy: &Path) {
    read_only(source)
        .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
        .unwrap();
}

/// A table and the column names it had when it was captured.
pub(crate) type TableShape = (String, Vec<String>);

/// Every ordinary table with its columns.
pub(crate) fn table_shapes(db: &Path) -> Vec<TableShape> {
    let c = read_only(db);
    let names: Vec<String> = c
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    names
        .into_iter()
        .map(|t| {
            let cols = c
                .prepare(&format!("PRAGMA table_info(\"{t}\")"))
                .unwrap()
                .query_map([], |r| r.get::<_, String>(1))
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            (t, cols)
        })
        .collect()
}

/// Every row of the given tables, restricted to the captured columns, as quoted text.
pub(crate) fn table_rows(db: &Path, tables: &[TableShape]) -> Vec<(String, Vec<Vec<String>>)> {
    let c = read_only(db);
    tables
        .iter()
        .map(|(table, cols)| {
            let list = cols
                .iter()
                .map(|c| format!("quote(\"{c}\")"))
                .collect::<Vec<_>>()
                .join(",");
            let mut s = c
                .prepare(&format!("SELECT {list} FROM \"{table}\" ORDER BY {list}"))
                .unwrap();
            let rows = s
                .query_map([], |r| {
                    (0..cols.len()).map(|i| r.get::<_, String>(i)).collect()
                })
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            (table.clone(), rows)
        })
        .collect()
}
