//! Local activation/replay cache. Rebuilt from retained immutable cores, never a
//! second canonical store. Local bundle rowid is only replay insertion order;
//! it never enters a core, causal reference, or cross-device ordering contract.
use super::codec::{self, EntityKind, EventRef, FieldValue, Operation, RowImage};
use super::reducer::{
    BaselineLookup, FacetId, FacetPrior, FacetPriors, KnownLookup, KnownRefs, ObservedEffect,
    ReducerError,
};
use super::sql_effects::{self as sql, Key};
use super::storage::{JournalError as E, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(super) type HeadKey = (EntityKind, Vec<String>, String);
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Head {
    pub event: EventRef,
    pub hash: [u8; 32],
}
/// In-memory derived history. At runtime this holds ONLY the foreign (imported)
/// history, which the import quotas bound to a few hundred events; the local history
/// lives in `sync_records`, `sync_removed` and `sync_entity_heads`. During tests it
/// is also the independent oracle that a full replay of the log produces.
#[derive(Default)]
pub(super) struct History {
    pub records: KnownRefs,
    pub heads: BTreeMap<HeadKey, Head>,
    pub removed: BTreeSet<Key>,
}
pub(super) struct Stream {
    pub origin: String,
    pub incarnation: String,
    pub seq: i64,
    pub hash: [u8; 32],
    pub history: History,
    /// True when the previous incarnation was kept because the external anchor
    /// still matches the database tip; false when a new incarnation was minted.
    pub continued: bool,
}

fn event_ref_from(
    origin: String,
    incarnation: String,
    seq: i64,
    event: String,
    hash: Vec<u8>,
) -> Result<EventRef> {
    let hash: [u8; 32] = hash.try_into().map_err(|_| E::CorruptCapability)?;
    Ok(EventRef {
        origin_id: origin,
        incarnation,
        seq: seq.to_string(),
        event_id: event,
        hash: codec::hash_hex(&hash),
    })
}
/// Creating event of a persisted record or removal (`sync_records` / `sync_removed`).
fn local_ref(c: &Connection, table: &str, key: &Key) -> Result<Option<EventRef>> {
    let row = c
        .query_row(
            &format!(
                "SELECT b.origin_id,b.incarnation,b.origin_seq,b.event_id,b.canonical_hash FROM {table} t JOIN sync_bundles b ON b.event_id=t.event_id WHERE t.entity_kind=?1 AND t.entity_key=?2"
            ),
            params![key.0.as_str(), sql::key_json(&key.1)?],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|_| E::Sql)?;
    row.map(|(o, i, q, e, h)| event_ref_from(o, i, q, e, h))
        .transpose()
}
/// Persisted local facet head with the event that wrote it.
fn local_head(c: &Connection, key: &HeadKey) -> Result<Option<Head>> {
    let row = c
        .query_row(
            "SELECT b.origin_id,b.incarnation,b.origin_seq,b.event_id,b.canonical_hash,h.state_hash FROM sync_entity_heads h JOIN sync_bundles b ON b.event_id=h.event_id WHERE h.entity_kind=?1 AND h.entity_key=?2 AND h.facet=?3",
            params![key.0.as_str(), sql::key_json(&key.1)?, key.2],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, Vec<u8>>(5)?,
                ))
            },
        )
        .optional()
        .map_err(|_| E::Sql)?;
    row.map(|(o, i, q, e, h, state)| {
        Ok(Head {
            event: event_ref_from(o, i, q, e, h)?,
            hash: state.try_into().map_err(|_| E::CorruptCapability)?,
        })
    })
    .transpose()
}
/// Database-backed view of the derived history. Local creations, removals and facet
/// heads are read from the persisted tables; only the small, import-bounded foreign
/// history and the pre-journal baselines are held in memory.
pub(super) struct Lookup<'a> {
    c: &'a Connection,
    foreign: &'a History,
}
/// Pre-journal ("legacy") baselines of the current activation, kept in a connection
/// temp table (database pages, not process memory), rebuilt at every activation.
const LEGACY_VIEW: &str = "temp.sync_legacy_view";
impl Lookup<'_> {
    pub fn record(&self, key: &Key) -> Result<Option<EventRef>> {
        if let Some(r) = local_ref(self.c, "sync_records", key)? {
            return Ok(Some(r));
        }
        Ok(self.foreign.records.get(key).cloned())
    }
    pub fn removed(&self, key: &Key) -> Result<bool> {
        Ok(self.foreign.removed.contains(key) || local_ref(self.c, "sync_removed", key)?.is_some())
    }
    pub fn is_legacy(&self, key: &Key) -> Result<bool> {
        self.c
            .query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM {LEGACY_VIEW} WHERE entity_kind=?1 AND entity_key=?2)"
                ),
                params![key.0.as_str(), sql::key_json(&key.1)?],
                |r| r.get(0),
            )
            .map_err(|_| E::Sql)
    }
    pub fn legacy_hash(&self, key: &Key, facet: &str) -> Result<Option<[u8; 32]>> {
        let hash: Option<Vec<u8>> = self
            .c
            .query_row(
                &format!(
                    "SELECT state_hash FROM {LEGACY_VIEW} WHERE entity_kind=?1 AND entity_key=?2 AND facet=?3"
                ),
                params![key.0.as_str(), sql::key_json(&key.1)?, facet],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| E::Sql)?;
        hash.map(|h| h.try_into().map_err(|_| E::CorruptCapability))
            .transpose()
    }
    pub fn head(&self, id: &HeadKey) -> Result<Option<Head>> {
        if let Some(h) = local_head(self.c, id)? {
            return Ok(Some(h));
        }
        Ok(self.foreign.heads.get(id).cloned())
    }
}
impl KnownLookup for Lookup<'_> {
    fn known(&self, id: &Key) -> std::result::Result<Option<EventRef>, ReducerError> {
        self.record(id).map_err(|_| ReducerError::LookupFailed)
    }
}
impl BaselineLookup for Lookup<'_> {
    fn is_baseline(&self, id: &Key) -> std::result::Result<bool, ReducerError> {
        self.is_legacy(id).map_err(|_| ReducerError::LookupFailed)
    }
}

pub(super) fn policy(c: &Connection) -> Result<()> {
    if !c.is_autocommit() {
        return Err(E::Unavailable);
    }
    let version: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|_| E::WrongSchema)?;
    if version != 10 {
        return Err(E::WrongSchema);
    }
    for (pragma, expected) in [
        ("PRAGMA foreign_keys", 1),
        ("PRAGMA synchronous", 2),
        ("PRAGMA query_only", 0),
    ] {
        let actual: i64 = c
            .query_row(pragma, [], |r| r.get(0))
            .map_err(|_| E::Unavailable)?;
        if actual != expected {
            return Err(E::Unavailable);
        }
    }
    empty(c)
}
pub(super) fn empty(c: &Connection) -> Result<()> {
    for table in ["sync_write_context", "sync_effects"] {
        let n: i64 = c
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .map_err(|_| E::Unavailable)?;
        if n != 0 {
            return Err(E::TransientState);
        }
    }
    Ok(())
}

pub(super) fn facet_hash(
    entity: EntityKind,
    key: &[String],
    facet: &str,
    row: &RowImage,
) -> Result<[u8; 32]> {
    let state = match codec::facets_of(entity).iter().find(|f| f.name == facet) {
        Some(def) => def
            .fields
            .iter()
            .map(|f| {
                row.get(*f)
                    .cloned()
                    .map(|v| ((*f).to_owned(), v))
                    .ok_or(E::MissingPrior)
            })
            .collect::<Result<RowImage>>()?,
        None if facet == "record" => row.clone(),
        _ => return Err(E::MissingPrior),
    };
    codec::facet_state_hash(entity, facet, key, &state).map_err(|_| E::Codec)
}

pub(super) fn updates(ops: &[Operation], event: &EventRef) -> Result<BTreeMap<HeadKey, Head>> {
    let mut result = BTreeMap::new();
    for op in ops {
        let (entity, key) = (op.entity(), op.key().to_vec());
        let mut push = |facet: &str, hash: [u8; 32]| {
            result.insert(
                (entity, key.clone(), facet.to_owned()),
                Head {
                    event: event.clone(),
                    hash,
                },
            );
        };
        match op {
            Operation::RecordCreate(c) => {
                push("record", facet_hash(entity, &key, "record", &c.after)?);
                for f in codec::facets_of(entity) {
                    push(f.name, facet_hash(entity, &key, f.name, &c.after)?);
                }
            }
            Operation::FacetUpdate(u) => {
                for facet in u.expected.keys() {
                    push(facet, facet_hash(entity, &key, facet, &u.after)?);
                }
            }
            Operation::RelationRemove(r) => {
                // Versioned local derived tombstone; original creation stays in
                // History.records and in relation.remove.observedCreate.
                let before = codec::facet_state_hash(entity, "record", &key, &r.before)
                    .map_err(|_| E::Codec)?;
                let state = RowImage::from([(
                    "removed_model_v1".into(),
                    FieldValue::Text(codec::hash_hex(&before)),
                )]);
                push(
                    "record",
                    codec::facet_state_hash(entity, "record", &key, &state)
                        .map_err(|_| E::Codec)?,
                );
            }
        }
    }
    Ok(result)
}

impl History {
    pub fn add_record(&mut self, key: Key, reference: EventRef) {
        self.records.insert(key, reference);
    }
    pub fn add_removed(&mut self, key: Key) {
        self.removed.insert(key);
    }
    pub fn put_head(&mut self, key: HeadKey, head: Head) {
        self.heads.insert(key, head);
    }
    pub fn head_or_insert(&mut self, key: HeadKey, head: Head) {
        self.heads.entry(key).or_insert(head);
    }
    pub fn extend_heads(&mut self, heads: impl IntoIterator<Item = (HeadKey, Head)>) {
        for (key, head) in heads {
            self.put_head(key, head);
        }
    }
    pub fn apply(&mut self, ops: &[Operation], event: &EventRef) -> Result<()> {
        for op in ops {
            let key = (op.entity(), op.key().to_vec());
            match op {
                Operation::RecordCreate(_) => {
                    if self.records.contains_key(&key) || self.removed.contains(&key) {
                        return Err(E::CorruptCapability);
                    }
                    self.add_record(key, event.clone());
                }
                Operation::RelationRemove(_) => {
                    self.add_removed(key);
                }
                _ => {}
            }
        }
        self.extend_heads(updates(ops, event)?);
        Ok(())
    }
}

pub(super) fn stored_head(c: &Connection, key: &HeadKey) -> Result<Option<(String, Vec<u8>)>> {
    let local=c.query_row("SELECT event_id,state_hash FROM sync_entity_heads WHERE entity_kind=?1 AND entity_key=?2 AND facet=?3",
        params![key.0.as_str(),sql::key_json(&key.1)?,key.2],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|_|E::Sql)?;
    if local.is_some() {
        Ok(local)
    } else {
        super::g3::head(c, key)
    }
}

/// Streams the whole log once and checks it exactly as the original replay did: field
/// and hash-chain validation per bundle, the tips against `sync_origins`, and that the
/// persisted creations, removals and facet heads equal what the log derives. The
/// derived facts go to connection temp tables, so memory does not grow with the log.
fn verify_log(c: &Connection, foreign: &History) -> Result<()> {
    const SCRATCH: [&str; 3] = [
        "temp.sync_verify_records",
        "temp.sync_verify_removed",
        "temp.sync_verify_heads",
    ];
    let drop_all = || {
        for t in SCRATCH {
            let _ = c.execute_batch(&format!("DROP TABLE IF EXISTS {t}"));
        }
    };
    drop_all();
    c.execute_batch(
        "CREATE TEMP TABLE sync_verify_records(entity_kind TEXT NOT NULL,entity_key TEXT NOT NULL,event_id TEXT NOT NULL,PRIMARY KEY(entity_kind,entity_key)) WITHOUT ROWID;
         CREATE TEMP TABLE sync_verify_removed(entity_kind TEXT NOT NULL,entity_key TEXT NOT NULL,event_id TEXT NOT NULL,PRIMARY KEY(entity_kind,entity_key)) WITHOUT ROWID;
         CREATE TEMP TABLE sync_verify_heads(entity_kind TEXT NOT NULL,entity_key TEXT NOT NULL,facet TEXT NOT NULL,event_id TEXT NOT NULL,state_hash BLOB NOT NULL,PRIMARY KEY(entity_kind,entity_key,facet)) WITHOUT ROWID;",
    )
    .map_err(|_| E::Sql)?;
    let result = verify_log_inner(c, foreign);
    drop_all();
    result
}
/// Derives one bundle's creations, removals and heads into the scratch tables.
fn derive(c: &Connection, foreign: &History, ops: &[Operation], event: &EventRef) -> Result<()> {
    for op in ops {
        let key = (op.entity(), op.key().to_vec());
        let kind = op.entity().as_str();
        let json = sql::key_json(op.key())?;
        match op {
            Operation::RecordCreate(_) => {
                let removed: bool = c
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM temp.sync_verify_removed WHERE entity_kind=?1 AND entity_key=?2)",
                        params![kind, json],
                        |r| r.get(0),
                    )
                    .map_err(|_| E::Sql)?;
                if removed
                    || foreign.records.contains_key(&key)
                    || foreign.removed.contains(&key)
                    || c.execute(
                        "INSERT INTO temp.sync_verify_records(entity_kind,entity_key,event_id) VALUES(?1,?2,?3)",
                        params![kind, json, event.event_id],
                    )
                    .is_err()
                {
                    return Err(E::CorruptCapability);
                }
            }
            Operation::RelationRemove(_) => {
                c.execute(
                    "INSERT OR IGNORE INTO temp.sync_verify_removed(entity_kind,entity_key,event_id) VALUES(?1,?2,?3)",
                    params![kind, json, event.event_id],
                )
                .map_err(|_| E::Sql)?;
            }
            Operation::FacetUpdate(_) => {}
        }
    }
    for (key, head) in updates(ops, event)? {
        c.execute(
            "INSERT OR REPLACE INTO temp.sync_verify_heads(entity_kind,entity_key,facet,event_id,state_hash) VALUES(?1,?2,?3,?4,?5)",
            params![key.0.as_str(), sql::key_json(&key.1)?, key.2, head.event.event_id, head.hash.as_slice()],
        )
        .map_err(|_| E::Sql)?;
    }
    Ok(())
}
/// True when two row sets are identical (both set differences are empty).
fn same_rows(c: &Connection, a: &str, b: &str) -> Result<bool> {
    c.query_row(
        &format!("SELECT NOT EXISTS(SELECT 1 FROM ({a} EXCEPT {b})) AND NOT EXISTS(SELECT 1 FROM ({b} EXCEPT {a}))"),
        [],
        |r| r.get(0),
    )
    .map_err(|_| E::Sql)
}
fn verify_log_inner(c: &Connection, foreign: &History) -> Result<()> {
    let mut tips: BTreeMap<(String, String), (i64, [u8; 32])> = BTreeMap::new();
    let mut q=c.prepare("SELECT event_id,bundle_id,origin_id,incarnation,origin_seq,canonical_bytes,canonical_hash,previous_hash,raw_effect_count,committed_at FROM sync_bundles ORDER BY rowid").map_err(|_|E::Sql)?;
    let mut rows = q.query([]).map_err(|_| E::Sql)?;
    while let Some(r) = rows.next().map_err(|_| E::Sql)? {
        let bytes: Vec<u8> = r.get(5).map_err(|_| E::CorruptCapability)?;
        let core = codec::decode_core_strict(&bytes).map_err(|_| E::CorruptCapability)?;
        let hash = codec::journal_event_hash(&bytes);
        let expected_hash: Vec<u8> = r.get(6).map_err(|_| E::CorruptCapability)?;
        let previous: Vec<u8> = r.get(7).map_err(|_| E::CorruptCapability)?;
        let event: String = r.get(0).map_err(|_| E::CorruptCapability)?;
        let bundle: String = r.get(1).map_err(|_| E::CorruptCapability)?;
        let origin: String = r.get(2).map_err(|_| E::CorruptCapability)?;
        let incarnation: String = r.get(3).map_err(|_| E::CorruptCapability)?;
        let seq: i64 = r.get(4).map_err(|_| E::CorruptCapability)?;
        let raw: i64 = r.get(8).map_err(|_| E::CorruptCapability)?;
        let committed: String = r.get(9).map_err(|_| E::CorruptCapability)?;
        let tip = tips
            .entry((origin.clone(), incarnation.clone()))
            .or_insert((0, [0; 32]));
        if tip.0.checked_add(1) != Some(seq)
            || previous != tip.1
            || expected_hash != hash
            || core.event_id != event
            || core.bundle_id != bundle
            || core.origin_id != origin
            || core.origin_incarnation != incarnation
            || core.origin_seq != seq.to_string()
            || core.previous_event_hash != codec::hash_hex(&tip.1)
            || core.raw_effect_count != raw.to_string()
            || core.committed_at != committed
        {
            return Err(E::CorruptCapability);
        }
        let reference = EventRef {
            origin_id: origin,
            incarnation,
            seq: seq.to_string(),
            event_id: event,
            hash: codec::hash_hex(&hash),
        };
        derive(c, foreign, &core.operations, &reference)?;
        *tip = (seq, hash);
    }
    let mut origins = c
        .prepare(
            "SELECT origin_id,incarnation,last_seq,last_hash,opened_at,sealed_at FROM sync_origins",
        )
        .map_err(|_| E::Sql)?;
    let mut rows = origins.query([]).map_err(|_| E::Sql)?;
    while let Some(r) = rows.next().map_err(|_| E::Sql)? {
        let o: String = r.get(0).map_err(|_| E::CorruptCapability)?;
        let i: String = r.get(1).map_err(|_| E::CorruptCapability)?;
        codec::validate_canonical_uuid(&o).map_err(|_| E::CorruptCapability)?;
        codec::validate_canonical_uuid(&i).map_err(|_| E::CorruptCapability)?;
        let opened: String = r.get(4).map_err(|_| E::CorruptCapability)?;
        codec::validate_timestamp(&opened).map_err(|_| E::CorruptCapability)?;
        let sealed: Option<String> = r.get(5).map_err(|_| E::CorruptCapability)?;
        if let Some(at) = sealed {
            codec::validate_timestamp(&at).map_err(|_| E::CorruptCapability)?;
        }
        let seq: i64 = r.get(2).map_err(|_| E::CorruptCapability)?;
        let hash: Vec<u8> = r.get(3).map_err(|_| E::CorruptCapability)?;
        if (seq, hash)
            != tips
                .remove(&(o, i))
                .map(|(s, h)| (s, h.to_vec()))
                .unwrap_or((0, vec![0; 32]))
        {
            return Err(E::CorruptCapability);
        }
    }
    if !tips.is_empty() {
        return Err(E::CorruptCapability);
    }
    if !same_rows(
        c,
        "SELECT entity_kind,entity_key,event_id FROM temp.sync_verify_records",
        "SELECT entity_kind,entity_key,event_id FROM sync_records",
    )? || !same_rows(
        c,
        "SELECT entity_kind,entity_key,event_id FROM temp.sync_verify_removed",
        "SELECT entity_kind,entity_key,event_id FROM sync_removed",
    )? {
        return Err(E::CorruptCapability);
    }
    if !same_rows(
        c,
        "SELECT entity_kind,entity_key,facet,event_id,state_hash FROM temp.sync_verify_heads",
        "SELECT entity_kind,entity_key,facet,event_id,state_hash FROM sync_entity_heads",
    )? {
        return Err(E::MissingPrior);
    }
    // Imported heads not shadowed by a durable local head must match the foreign history.
    let shadow = "NOT EXISTS(SELECT 1 FROM sync_entity_heads h WHERE h.entity_kind=g.entity AND h.entity_key=g.key_json AND h.facet=g.facet)";
    let imported = if super::g3::d4_installed(c).map_err(|_| E::Sql)? {
        Some(format!(
            "SELECT entity,key_json,facet,event,hash FROM import_d4_heads g WHERE {shadow}"
        ))
    } else if super::g3::history_installed(c).map_err(|_| E::Sql)? {
        Some(format!("SELECT entity,key_json,facet,event,hash FROM (SELECT * FROM import_g3_heads UNION ALL SELECT * FROM import_history_heads) g WHERE {shadow}"))
    } else if super::g3::installed(c).map_err(|_| E::Sql)? {
        Some(format!(
            "SELECT entity,key_json,facet,event,hash FROM import_g3_heads g WHERE {shadow}"
        ))
    } else {
        None
    };
    let mut seen = 0usize;
    if let Some(query) = imported {
        let mut heads = c.prepare(&query).map_err(|_| E::Sql)?;
        let mut rows = heads.query([]).map_err(|_| E::Sql)?;
        while let Some(r) = rows.next().map_err(|_| E::Sql)? {
            let e: String = r.get(0).map_err(|_| E::CorruptCapability)?;
            let e = EntityKind::from_str(&e).map_err(|_| E::CorruptCapability)?;
            let k: String = r.get(1).map_err(|_| E::CorruptCapability)?;
            let k = sql::key(e, &k)?;
            let f: String = r.get(2).map_err(|_| E::CorruptCapability)?;
            let expected = foreign.heads.get(&(e, k, f)).ok_or(E::MissingPrior)?;
            let event: String = r.get(3).map_err(|_| E::CorruptCapability)?;
            let hash: Vec<u8> = r.get(4).map_err(|_| E::CorruptCapability)?;
            if event != expected.event.event_id || hash != expected.hash {
                return Err(E::MissingPrior);
            }
            seen += 1;
        }
    }
    let mut unshadowed = 0usize;
    for key in foreign.heads.keys() {
        let local: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sync_entity_heads WHERE entity_kind=?1 AND entity_key=?2 AND facet=?3)",
                params![key.0.as_str(), sql::key_json(&key.1)?, key.2],
                |r| r.get(0),
            )
            .map_err(|_| E::Sql)?;
        unshadowed += usize::from(!local);
    }
    if seen != unshadowed {
        return Err(E::MissingPrior);
    }
    Ok(())
}

/// Test oracle: the original full in-memory replay. Production activation uses
/// `verify_log`, which derives the same facts into temp tables.
#[cfg(test)]
pub(super) fn recover_history(c: &Connection, _budget: u64) -> Result<History> {
    let mut result = super::g3::replay(c)?;
    let mut tips: BTreeMap<(String, String), (i64, [u8; 32])> = BTreeMap::new();
    let mut q=c.prepare("SELECT event_id,bundle_id,origin_id,incarnation,origin_seq,canonical_bytes,canonical_hash,previous_hash,raw_effect_count,committed_at FROM sync_bundles ORDER BY rowid").map_err(|_|E::Sql)?;
    let mut rows = q.query([]).map_err(|_| E::Sql)?;
    while let Some(r) = rows.next().map_err(|_| E::Sql)? {
        let bytes: Vec<u8> = r.get(5).map_err(|_| E::CorruptCapability)?;
        let core = codec::decode_core_strict(&bytes).map_err(|_| E::CorruptCapability)?;
        let hash = codec::journal_event_hash(&bytes);
        let expected_hash: Vec<u8> = r.get(6).map_err(|_| E::CorruptCapability)?;
        let previous: Vec<u8> = r.get(7).map_err(|_| E::CorruptCapability)?;
        let event: String = r.get(0).map_err(|_| E::CorruptCapability)?;
        let bundle: String = r.get(1).map_err(|_| E::CorruptCapability)?;
        let origin: String = r.get(2).map_err(|_| E::CorruptCapability)?;
        let incarnation: String = r.get(3).map_err(|_| E::CorruptCapability)?;
        let seq: i64 = r.get(4).map_err(|_| E::CorruptCapability)?;
        let raw: i64 = r.get(8).map_err(|_| E::CorruptCapability)?;
        let committed: String = r.get(9).map_err(|_| E::CorruptCapability)?;
        let tip = tips
            .entry((origin.clone(), incarnation.clone()))
            .or_insert((0, [0; 32]));
        if tip.0.checked_add(1) != Some(seq)
            || previous != tip.1
            || expected_hash != hash
            || core.event_id != event
            || core.bundle_id != bundle
            || core.origin_id != origin
            || core.origin_incarnation != incarnation
            || core.origin_seq != seq.to_string()
            || core.previous_event_hash != codec::hash_hex(&tip.1)
            || core.raw_effect_count != raw.to_string()
            || core.committed_at != committed
        {
            return Err(E::CorruptCapability);
        }
        let reference = EventRef {
            origin_id: origin,
            incarnation,
            seq: seq.to_string(),
            event_id: event,
            hash: codec::hash_hex(&hash),
        };
        result.apply(&core.operations, &reference)?;
        *tip = (seq, hash);
    }
    let mut origins = c
        .prepare(
            "SELECT origin_id,incarnation,last_seq,last_hash,opened_at,sealed_at FROM sync_origins",
        )
        .map_err(|_| E::Sql)?;
    let mut rows = origins.query([]).map_err(|_| E::Sql)?;
    while let Some(r) = rows.next().map_err(|_| E::Sql)? {
        let o: String = r.get(0).map_err(|_| E::CorruptCapability)?;
        let i: String = r.get(1).map_err(|_| E::CorruptCapability)?;
        codec::validate_canonical_uuid(&o).map_err(|_| E::CorruptCapability)?;
        codec::validate_canonical_uuid(&i).map_err(|_| E::CorruptCapability)?;
        let opened: String = r.get(4).map_err(|_| E::CorruptCapability)?;
        codec::validate_timestamp(&opened).map_err(|_| E::CorruptCapability)?;
        let sealed: Option<String> = r.get(5).map_err(|_| E::CorruptCapability)?;
        if let Some(at) = sealed {
            codec::validate_timestamp(&at).map_err(|_| E::CorruptCapability)?;
        }
        let seq: i64 = r.get(2).map_err(|_| E::CorruptCapability)?;
        let hash: Vec<u8> = r.get(3).map_err(|_| E::CorruptCapability)?;
        if (seq, hash)
            != tips
                .remove(&(o, i))
                .map(|(s, h)| (s, h.to_vec()))
                .unwrap_or((0, vec![0; 32]))
        {
            return Err(E::CorruptCapability);
        }
    }
    if !tips.is_empty() {
        return Err(E::CorruptCapability);
    }
    let foreign = super::g3::installed(c).map_err(|_| E::Sql)?;
    let query = if super::g3::d4_installed(c).map_err(|_| E::Sql)? {
        "SELECT entity_kind,entity_key,facet,event_id,state_hash FROM sync_entity_heads UNION ALL SELECT entity,key_json,facet,event,hash FROM import_d4_heads g WHERE NOT EXISTS(SELECT 1 FROM sync_entity_heads h WHERE h.entity_kind=g.entity AND h.entity_key=g.key_json AND h.facet=g.facet)"
    } else if super::g3::history_installed(c).map_err(|_| E::Sql)? {
        "SELECT entity_kind,entity_key,facet,event_id,state_hash FROM sync_entity_heads UNION ALL SELECT entity,key_json,facet,event,hash FROM (SELECT * FROM import_g3_heads UNION ALL SELECT * FROM import_history_heads) g WHERE NOT EXISTS(SELECT 1 FROM sync_entity_heads h WHERE h.entity_kind=g.entity AND h.entity_key=g.key_json AND h.facet=g.facet)"
    } else if foreign {
        "SELECT entity_kind,entity_key,facet,event_id,state_hash FROM sync_entity_heads UNION ALL SELECT entity,key_json,facet,event,hash FROM import_g3_heads g WHERE NOT EXISTS(SELECT 1 FROM sync_entity_heads h WHERE h.entity_kind=g.entity AND h.entity_key=g.key_json AND h.facet=g.facet)"
    } else {
        "SELECT entity_kind,entity_key,facet,event_id,state_hash FROM sync_entity_heads"
    };
    let mut heads = c.prepare(query).map_err(|_| E::Sql)?;
    let mut rows = heads.query([]).map_err(|_| E::Sql)?;
    let mut count = 0;
    while let Some(r) = rows.next().map_err(|_| E::Sql)? {
        let e: String = r.get(0).map_err(|_| E::CorruptCapability)?;
        let e = EntityKind::from_str(&e).map_err(|_| E::CorruptCapability)?;
        let k: String = r.get(1).map_err(|_| E::CorruptCapability)?;
        let k = sql::key(e, &k)?;
        let f: String = r.get(2).map_err(|_| E::CorruptCapability)?;
        let expected = result.heads.get(&(e, k, f)).ok_or(E::MissingPrior)?;
        let event: String = r.get(3).map_err(|_| E::CorruptCapability)?;
        let hash: Vec<u8> = r.get(4).map_err(|_| E::CorruptCapability)?;
        if event != expected.event.event_id || hash != expected.hash {
            return Err(E::MissingPrior);
        }
        count += 1;
    }
    if count != result.heads.len() {
        return Err(E::MissingPrior);
    }
    Ok(result)
}

/// Read-only identity reconciliation using the same retained-history validation
/// as activation. No new origin, event, or sequence is allocated here.
pub(super) fn reconcile_event(
    c: &Connection,
    event_id: Uuid,
    budget: u64,
) -> Result<Option<EventRef>> {
    let _ = budget;
    verify_log(c, &super::g3::replay(c)?)?;
    c.query_row("SELECT origin_id,incarnation,origin_seq,event_id,canonical_hash FROM sync_bundles WHERE event_id=?1", [event_id.to_string()], |r| {
        let hash: Vec<u8> = r.get(4)?;
        Ok(EventRef { origin_id: r.get(0)?, incarnation: r.get(1)?, seq: r.get::<_, i64>(2)?.to_string(), event_id: r.get(3)?, hash: codec::hash_hex(&hash.try_into().map_err(|_| rusqlite::Error::InvalidQuery)?) })
    }).optional().map_err(|e| e.into())
}

pub(super) fn initialize(
    c: &Connection,
    now: &str,
    budget: u64,
    anchor: Option<&super::anchor::Anchor>,
) -> Result<Stream> {
    let _ = budget;
    let foreign = super::g3::replay(c)?;
    verify_log(c, &foreign)?;
    let pointer: Option<(String, String)> = c
        .query_row(
            "SELECT origin_id,active_incarnation FROM sync_local WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|_| E::CorruptCapability)?;
    let active: Option<(String, String)> = c
        .query_row(
            "SELECT origin_id,incarnation FROM sync_origins WHERE status='active'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|_| E::CorruptCapability)?;
    let count: i64 = c
        .query_row("SELECT count(*) FROM sync_origins", [], |r| r.get(0))
        .map_err(|_| E::Sql)?;
    let origin = match (&pointer, &active) {
        (None, None) if count == 0 => Uuid::new_v4().to_string(),
        (Some(p), Some(a)) if p == a => p.0.clone(),
        _ => return Err(E::CorruptCapability),
    };
    c.execute_batch(&format!(
        "DROP TABLE IF EXISTS {LEGACY_VIEW};
         CREATE TEMP TABLE sync_legacy_view(entity_kind TEXT NOT NULL,entity_key TEXT NOT NULL,facet TEXT NOT NULL,state_hash BLOB NOT NULL,PRIMARY KEY(entity_kind,entity_key,facet)) WITHOUT ROWID;"
    ))
    .map_err(|_| E::Sql)?;
    let lookup = Lookup {
        c,
        foreign: &foreign,
    };
    for entity in sql::ENTITIES {
        let query = format!(
            "SELECT {} FROM {}",
            entity.key_fields().join(","),
            entity.as_str()
        );
        let mut q = c.prepare(&query).map_err(|_| E::Sql)?;
        let mut rows = q.query([]).map_err(|_| E::Sql)?;
        while let Some(r) = rows.next().map_err(|_| E::Sql)? {
            let mut key = Vec::new();
            for i in 0..entity.key_fields().len() {
                key.push(if entity.key_element_is_decimal(i) {
                    r.get::<_, i64>(i)
                        .map_err(|_| E::InvalidEffect)?
                        .to_string()
                } else {
                    r.get(i).map_err(|_| E::InvalidEffect)?
                });
            }
            let row = sql::reread(c, entity, &key)?.ok_or(E::MissingFinalProjection)?;
            if entity == EntityKind::KnowledgeObjects
                && matches!(row.get("current_revision_id"), Some(FieldValue::Null))
            {
                return Err(E::IncompleteClosure);
            }
            let identity = (entity, key.clone());
            if lookup.removed(&identity)? {
                return Err(E::CorruptCapability);
            }
            for facet in codec::facets_of(entity) {
                if let Some(h) = lookup.head(&(entity, key.clone(), facet.name.into()))? {
                    if h.hash != facet_hash(entity, &key, facet.name, &row)? {
                        return Err(E::MissingPrior);
                    }
                }
            }
            if lookup.record(&identity)?.is_none() {
                // Pre-journal row: its baseline is its state at this activation.
                let mut hashes = BTreeMap::from([(
                    "#record".to_string(),
                    codec::facet_state_hash(entity, "record", &key, &row).map_err(|_| E::Codec)?,
                )]);
                for f in codec::facets_of(entity) {
                    hashes.insert(f.name.into(), facet_hash(entity, &key, f.name, &row)?);
                }
                let json = sql::key_json(&key)?;
                for (facet, hash) in hashes {
                    c.execute(
                        &format!("INSERT INTO {LEGACY_VIEW}(entity_kind,entity_key,facet,state_hash) VALUES(?1,?2,?3,?4)"),
                        params![entity.as_str(), json, facet, hash.as_slice()],
                    )
                    .map_err(|_| E::Sql)?;
                }
            } else if !entity.is_facet_mutable()
                && lookup
                    .head(&(entity, key.clone(), "record".into()))?
                    .ok_or(E::MissingPrior)?
                    .hash
                    != facet_hash(entity, &key, "record", &row)?
            {
                return Err(E::CorruptCapability);
            }
        }
    }
    // Every persisted creation must still have its row, unless it was removed.
    for source in ["sync_records", "foreign"] {
        let keys: Vec<Key> = if source == "foreign" {
            foreign.records.keys().cloned().collect()
        } else {
            let mut q = c
                .prepare("SELECT entity_kind,entity_key FROM sync_records")
                .map_err(|_| E::Sql)?;
            let rows = q
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|_| E::Sql)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| E::Sql)?;
            let mut out = Vec::with_capacity(rows.len());
            for (kind, json) in rows {
                let e = EntityKind::from_str(&kind).map_err(|_| E::CorruptCapability)?;
                out.push((e, sql::key(e, &json)?));
            }
            out
        };
        for k in keys {
            if sql::reread(c, k.0, &k.1)?.is_none() && !lookup.removed(&k)? {
                return Err(E::CorruptCapability);
            }
        }
    }
    // Keep the active incarnation only when the external anchor proves the
    // database was not rolled back. Anything else rotates (rollback suspected).
    if let (Some((o, i)), Some(a)) = (&active, anchor) {
        if let Some((seq, hash)) = continuation_tip(c, o, i, a)? {
            return Ok(Stream {
                origin: o.clone(),
                incarnation: i.clone(),
                seq,
                hash,
                history: foreign,
                continued: true,
            });
        }
    }
    if let Some((o, i)) = active {
        c.execute("UPDATE sync_origins SET status='sealed',sealed_at=?3 WHERE origin_id=?1 AND incarnation=?2",params![o,i,now]).map_err(|_|E::Sql)?;
    }
    let incarnation = Uuid::new_v4().to_string();
    c.execute("INSERT INTO sync_origins(origin_id,incarnation,status,opened_at) VALUES(?1,?2,'active',?3)",params![origin,incarnation,now]).map_err(|_|E::Sql)?;
    c.execute("INSERT INTO sync_local(singleton,origin_id,active_incarnation,bootstrap_required) VALUES(1,?1,?2,1) ON CONFLICT(singleton) DO UPDATE SET active_incarnation=excluded.active_incarnation",params![origin,incarnation]).map_err(|_|E::Sql)?;
    Ok(Stream {
        origin,
        incarnation,
        seq: 0,
        hash: [0; 32],
        history: foreign,
        continued: false,
    })
}

/// (sequence, hash) of the tip to continue from, or None if the anchor does not
/// match: wrong incarnation, anchor AHEAD of the database, or a different hash
/// at the anchored sequence. The hash chain itself was verified by recover_history.
fn continuation_tip(
    c: &Connection,
    origin: &str,
    incarnation: &str,
    anchor: &super::anchor::Anchor,
) -> Result<Option<(i64, [u8; 32])>> {
    if anchor.origin != origin || anchor.incarnation != incarnation {
        return Ok(None);
    }
    let tip: Option<(i64, Vec<u8>)> = c
        .query_row(
            "SELECT origin_seq,canonical_hash FROM sync_bundles WHERE origin_id=?1 AND incarnation=?2 ORDER BY origin_seq DESC LIMIT 1",
            params![origin, incarnation],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|_| E::Sql)?;
    let (seq, hash) = match tip {
        Some((seq, hash)) => (seq, hash.try_into().map_err(|_| E::CorruptCapability)?),
        None => (0, [0u8; 32]),
    };
    // An anchor AHEAD of the database (a restored older file) has no bundle at its
    // sequence, so the comparison below fails and the incarnation rotates.
    if anchor.seq > 0 {
        let at: Option<Vec<u8>> = c
            .query_row(
                "SELECT canonical_hash FROM sync_bundles WHERE origin_id=?1 AND incarnation=?2 AND origin_seq=?3",
                params![origin, incarnation, anchor.seq],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| E::Sql)?;
        if at.as_deref() != Some(anchor.hash.as_slice()) {
            return Ok(None);
        }
    }
    Ok(Some((seq, hash)))
}

impl Stream {
    /// Import commits may arrive while this local kernel remains alive. Only
    /// foreign creations/tombstones are merged. D4 advances imported-owned
    /// heads only where no durable local head exists; local selections win.
    /// Rebuild from retained originals under the same owner lock, without
    /// rotating the local origin/incarnation or manufacturing a local event.
    pub fn refresh_imports(&mut self, c: &Connection, budget: u64) -> Result<()> {
        let foreign = super::g3::replay(c)?;
        for (key, reference) in foreign.records {
            if let Some(prior) = self.history.records.get(&key) {
                if prior != &reference {
                    return Err(E::CorruptCapability);
                }
            } else {
                // A foreign creation may not collide with a local creation, a local or
                // foreign removal, or a pre-journal row.
                if local_ref(c, "sync_records", &key)?.is_some()
                    || local_ref(c, "sync_removed", &key)?.is_some()
                    || self.history.removed.contains(&key)
                    || self.lookup(c).is_legacy(&key)?
                {
                    return Err(E::CorruptCapability);
                }
                self.history.add_record(key, reference);
            }
        }
        let d4 = super::g3::d4_installed(c).map_err(|_| E::Sql)?;
        for key in foreign.removed {
            self.history.add_removed(key);
        }
        for (key, head) in foreign.heads {
            // A durable local head always wins over an imported one.
            let local: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM sync_entity_heads WHERE entity_kind=?1 AND entity_key=?2 AND facet=?3)",params![key.0.as_str(),sql::key_json(&key.1)?,key.2],|r|r.get(0)).map_err(|_|E::Sql)?;
            if local {
                continue;
            }
            if d4 {
                self.history.put_head(key, head);
            } else {
                self.history.head_or_insert(key, head);
            }
        }
        let _ = budget;
        Ok(())
    }
    pub fn lookup<'a>(&'a self, c: &'a Connection) -> Lookup<'a> {
        Lookup {
            c,
            foreign: &self.history,
        }
    }
    pub fn check(&self, c: &Connection) -> Result<()> {
        let row:(String,String,i64,Vec<u8>)=c.query_row("SELECT o.origin_id,o.incarnation,o.last_seq,o.last_hash FROM sync_local l JOIN sync_origins o ON o.origin_id=l.origin_id AND o.incarnation=l.active_incarnation WHERE l.singleton=1 AND o.status='active'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|E::CorruptCapability)?;
        if row
            != (
                self.origin.clone(),
                self.incarnation.clone(),
                self.seq,
                self.hash.to_vec(),
            )
        {
            return Err(E::CorruptCapability);
        }
        Ok(())
    }
    pub fn priors(&self, c: &Connection, effects: &[ObservedEffect]) -> Result<FacetPriors> {
        let mut first = BTreeMap::new();
        for e in effects {
            first
                .entry((e.entity, e.key.clone()))
                .or_insert(e.before.as_ref());
        }
        let mut result = FacetPriors::new();
        let lookup = self.lookup(c);
        for ((entity, key), before) in first {
            let Some(before) = before else { continue };
            if !entity.is_facet_mutable() {
                let hash = facet_hash(entity, &key, "record", before)?;
                if let Some(expected) = lookup.head(&(entity, key.clone(), "record".into()))? {
                    if hash != expected.hash
                        || stored_head(c, &(entity, key.clone(), "record".into()))?
                            != Some((expected.event.event_id.clone(), expected.hash.to_vec()))
                    {
                        return Err(E::MissingPrior);
                    }
                } else if lookup.legacy_hash(&(entity, key.clone()), "#record")? != Some(hash) {
                    return Err(E::MissingPrior);
                }
            }
            for f in codec::facets_of(entity) {
                let identity = (entity, key.clone(), f.name.into());
                let stored = stored_head(c, &identity)?;
                let prior = if let Some(expected) = lookup.head(&identity)? {
                    if stored != Some((expected.event.event_id.clone(), expected.hash.to_vec()))
                        || expected.hash != facet_hash(entity, &key, f.name, before)?
                    {
                        return Err(E::MissingPrior);
                    }
                    FacetPrior::Event(expected.event.clone())
                } else {
                    if stored.is_some()
                        || lookup.legacy_hash(&(entity, key.clone()), f.name)?
                            != Some(facet_hash(entity, &key, f.name, before)?)
                    {
                        return Err(E::MissingPrior);
                    }
                    FacetPrior::LegacyBaseline
                };
                result.insert(
                    (
                        entity,
                        key.clone(),
                        FacetId::of(entity, f.name).ok_or(E::MissingPrior)?,
                    ),
                    prior,
                );
            }
        }
        Ok(result)
    }
}
