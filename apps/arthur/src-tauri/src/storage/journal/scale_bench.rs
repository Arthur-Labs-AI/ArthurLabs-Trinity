//! Scale MEASUREMENTS for the checkpoint design (`m05-checkpoint-scale-design-DRAFT.md`).
//! Every test is `#[ignore]`: they print numbers and assert nothing about speed, so they
//! never slow or flake the normal suite. Run explicitly, one thread:
//! `cargo test --lib scale_ -- --ignored --nocapture --test-threads=1`
//! Synthetic data only. Debug builds are slower than release; always say which one.
use super::storage::{JournalKernel, Limits};
use super::storage_tests::upgrade;
use crate::storage::capture_store::{CaptureStore, CreateCaptureInput};
use crate::storage::knowledge_store::NewKnowledgeObject;
use crate::storage::lineage_store::Changes;
use crate::storage::relation_store::NewRelation;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

struct Disk {
    dir: tempfile::TempDir,
}
impl Disk {
    fn new() -> (Self, CaptureStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = CaptureStore::open_v9(&dir.path().join("scale.db")).unwrap();
        upgrade(&store);
        (Self { dir }, store)
    }
    fn anchor(&self) -> std::path::PathBuf {
        super::anchor::Anchor::path(self.dir.path())
    }
    fn db_bytes(&self) -> u64 {
        std::fs::metadata(self.dir.path().join("scale.db"))
            .map(|m| m.len())
            .unwrap_or(0)
    }
}

/// Deterministic text of about `chars` code points, mixing Latin and Cyrillic.
fn text(seed: usize, chars: usize) -> String {
    const WORDS: [&str; 12] = [
        "idea",
        "проект",
        "meeting",
        "срещата",
        "notes",
        "бележки",
        "design",
        "решение",
        "follow",
        "up",
        "задача",
        "review",
    ];
    let mut s = String::with_capacity(chars + 16);
    let mut i = seed;
    while s.chars().count() < chars {
        s.push_str(WORDS[i % WORDS.len()]);
        s.push(' ');
        i = i.wrapping_mul(31).wrapping_add(7);
    }
    s.chars().take(chars).collect()
}
fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}
fn last_bundle(s: &CaptureStore) -> (i64, i64) {
    s.connection
        .lock()
        .unwrap()
        .query_row(
            "SELECT length(canonical_bytes),raw_effect_count FROM sync_bundles ORDER BY rowid DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}
fn count(s: &CaptureStore, q: &str) -> i64 {
    s.query_i64_for_test(q)
}
fn changes(title: &str) -> Changes {
    Changes {
        kind: None,
        title: Some(title.into()),
        body: None,
    }
}

#[derive(Default)]
struct Kind {
    bytes: Vec<f64>,
    effects: Vec<f64>,
    millis: Vec<f64>,
}
fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let v = f();
    (v, t.elapsed().as_secs_f64() * 1000.0)
}

#[test]
#[ignore = "measurement; run explicitly"]
fn scale_a_event_sizes_by_kind_and_write_latency() {
    let (disk, store) = Disk::new();
    let k = JournalKernel::activate_persistent(&store, Limits::candidate(), disk.anchor()).unwrap();
    let mut by: BTreeMap<&str, Kind> = BTreeMap::new();
    let mut objects: Vec<String> = Vec::new();
    let sessions = 800;
    let started = Instant::now();
    let record = |by: &mut BTreeMap<&str, Kind>, name: &'static str, ms: f64| {
        let (bytes, effects) = last_bundle(&store);
        let e = by.entry(name).or_default();
        e.bytes.push(bytes as f64);
        e.effects.push(effects as f64);
        e.millis.push(ms);
    };
    for i in 0..sessions {
        // Capture lengths: most are short, some medium, a few at the 20,000 code point maximum.
        let chars = match i % 20 {
            0 => 20_000,
            1..=4 => 1_500,
            _ => 90,
        };
        let (cap, ms) = timed(|| {
            k.write(|w| {
                w.create_capture(CreateCaptureInput {
                    source: "text".into(),
                    content: text(i, chars),
                    project_id: None,
                })
            })
            .unwrap()
        });
        record(&mut by, "capture", ms);
        let (made, ms) = timed(|| {
            k.write(|w| {
                w.record_distillation(
                    &cap.id,
                    (0..2)
                        .map(|n| NewKnowledgeObject {
                            kind: "idea".into(),
                            title: format!("Idea {i}.{n}"),
                            body: text(i + n, 240),
                            source_start: 0,
                            source_end: 4,
                        })
                        .collect(),
                )
            })
            .unwrap()
        });
        record(&mut by, "distillation (2 objects)", ms);
        objects.extend(made.into_iter().map(|o| o.id));
        if i % 3 == 0 {
            let id = objects[(i * 7) % objects.len()].clone();
            let (_, ms) = timed(|| {
                k.write(|w| w.update_object(&id, changes(&format!("Edited {i}"))))
                    .unwrap()
            });
            record(&mut by, "edit (new revision)", ms);
        }
        if i % 4 == 0 && objects.len() >= 2 {
            let a = objects[objects.len() - 1].clone();
            let b = objects[objects.len() - 2].clone();
            let (_, ms) = timed(|| {
                k.write(|w| {
                    w.create_relation(
                        NewRelation {
                            kind: "extends".into(),
                            source_object_id: a.clone(),
                            target_object_id: b.clone(),
                        },
                        "user",
                    )
                })
                .unwrap()
            });
            record(&mut by, "relation", ms);
        }
        if i % 25 == 0 {
            let (_, ms) = timed(|| {
                k.write(|w| w.create_project(&format!("Project {i}")))
                    .unwrap()
            });
            record(&mut by, "project", ms);
        }
    }
    let total = started.elapsed();
    println!("--- SCALE A: event sizes by kind and write latency ({sessions} sessions) ---");
    println!(
        "{:<26}{:>6}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}",
        "kind", "n", "avgB", "p50B", "p95B", "maxB", "effects", "p50ms", "p95ms"
    );
    let mut all_bytes = 0.0;
    let mut all_n = 0;
    for (name, kind) in &mut by {
        kind.bytes.sort_by(|a, b| a.partial_cmp(b).unwrap());
        kind.millis.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = kind.bytes.len();
        let avg = kind.bytes.iter().sum::<f64>() / n as f64;
        let eff = kind.effects.iter().sum::<f64>() / n as f64;
        all_bytes += kind.bytes.iter().sum::<f64>();
        all_n += n;
        println!(
            "{:<26}{:>6}{:>9.0}{:>9.0}{:>9.0}{:>9.0}{:>9.1}{:>9.1}{:>9.1}",
            name,
            n,
            avg,
            percentile(&kind.bytes, 0.5),
            percentile(&kind.bytes, 0.95),
            kind.bytes.last().unwrap(),
            eff,
            percentile(&kind.millis, 0.5),
            percentile(&kind.millis, 0.95)
        );
    }
    let db = disk.db_bytes();
    println!(
        "events={all_n} canonicalBytes={all_bytes:.0} dbFileBytes={db} dbBytesPerEvent={:.0} \
         canonicalShareOfDb={:.0}% wallClock={:.1}s",
        db as f64 / all_n as f64,
        100.0 * all_bytes / db as f64,
        total.as_secs_f64()
    );
    println!(
        "rows: captures={} objects={} revisions={} relations={} bundles={} effects={}",
        count(&store, "SELECT count(*) FROM captures"),
        count(&store, "SELECT count(*) FROM knowledge_objects"),
        count(&store, "SELECT count(*) FROM thought_revisions"),
        count(&store, "SELECT count(*) FROM relations"),
        count(&store, "SELECT count(*) FROM sync_bundles"),
        count(&store, "SELECT count(*) FROM sync_effects"),
    );
}

#[test]
#[ignore = "measurement; run explicitly"]
fn scale_b_activation_and_database_growth_versus_log_length() {
    let (disk, store) = Disk::new();
    println!("--- SCALE B: activation cost and growth vs log length (short captures) ---");
    println!(
        "{:>8}{:>12}{:>14}{:>12}{:>12}{:>14}{:>16}",
        "events", "writeEv/s", "activateMs", "scanMs", "dbMB", "dbBytes/event", "quotaCheckMs"
    );
    let mut written = 0usize;
    for target in [250usize, 1_000, 4_000, 16_000] {
        let started = Instant::now();
        let before = written;
        {
            let k = JournalKernel::activate_persistent(&store, Limits::candidate(), disk.anchor())
                .unwrap();
            while written < target {
                k.write(|w| {
                    w.create_capture(CreateCaptureInput {
                        source: "text".into(),
                        content: text(written, 90),
                        project_id: None,
                    })
                })
                .unwrap();
                written += 1;
            }
        }
        let rate = (written - before) as f64 / started.elapsed().as_secs_f64();
        let (_k, ms) = timed(|| {
            JournalKernel::activate_persistent(&store, Limits::candidate(), disk.anchor()).unwrap()
        });
        let db = disk.db_bytes();
        // The journal's own logical quota check, which every write runs.
        let (_, quota_ms) = timed(|| {
            let c = store.connection.lock().unwrap();
            super::storage::check_quota_for_test(&c, Limits::candidate()).unwrap();
        });
        // recover_history alone (the full bundle scan and hash-chain check), via the
        // read-only reconciliation entry point. The rest of activation is the live-row audit.
        let (_, scan_ms) = timed(|| {
            JournalKernel::reconcile_event(&store, uuid::Uuid::nil(), 64 * 1024 * 1024).unwrap()
        });
        println!(
            "{:>8}{:>12.0}{:>14.1}{:>12.1}{:>12.1}{:>14.0}{:>16.2}",
            written,
            rate,
            ms,
            scan_ms,
            db as f64 / 1_048_576.0,
            db as f64 / written as f64,
            quota_ms
        );
    }
}

#[test]
#[ignore = "measurement; run explicitly"]
fn scale_d_p256_verify_cost_for_prefix_reads() {
    use ring::signature::{
        EcdsaKeyPair, KeyPair, UnparsedPublicKey, ECDSA_P256_SHA256_FIXED,
        ECDSA_P256_SHA256_FIXED_SIGNING,
    };
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng).unwrap();
    let message = [7u8; 600];
    let signature = pair.sign(&rng, &message).unwrap();
    let key = UnparsedPublicKey::new(
        &ECDSA_P256_SHA256_FIXED,
        pair.public_key().as_ref().to_vec(),
    );
    let n = 2_000;
    let t = Instant::now();
    for _ in 0..n {
        key.verify(&message, signature.as_ref()).unwrap();
    }
    let per: Duration = t.elapsed() / n;
    println!("--- SCALE D: ECDSA P-256 verify ---");
    println!("one verification: {per:?} (ring, this build profile)");
    for events in [256u32, 1_000, 10_000, 100_000] {
        println!(
            "prefix() re-verify of {events} originals ~ {:.1} ms (signatures only, excluding SQL)",
            (per * events).as_secs_f64() * 1000.0
        );
    }
}

#[test]
#[ignore = "measurement; run explicitly"]
fn scale_e_control_plain_capture_write_without_the_journal() {
    // Same disk, same FULL synchronous setting, no journal: separates the cost of the
    // durable commit itself from the journal's own overhead in scale A.
    let dir = tempfile::tempdir().unwrap();
    let store = CaptureStore::open(&dir.path().join("plain.db")).unwrap();
    let mut millis = Vec::new();
    for i in 0..400 {
        let (_, ms) = timed(|| {
            store
                .create(CreateCaptureInput {
                    source: "text".into(),
                    content: text(i, 90),
                    project_id: None,
                })
                .unwrap()
        });
        millis.push(ms);
    }
    millis.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let db = std::fs::metadata(dir.path().join("plain.db"))
        .unwrap()
        .len();
    println!("--- SCALE E: plain v9 capture write (no journal) ---");
    println!(
        "n=400 p50={:.1}ms p95={:.1}ms dbBytesPerCapture={:.0}",
        percentile(&millis, 0.5),
        percentile(&millis, 0.95),
        db as f64 / 400.0
    );
}

#[test]
#[ignore = "measurement; run explicitly (minutes): ARTHUR_SCALE_ROWS overrides the 40,000 default"]
fn scale_g_activation_beyond_the_old_in_memory_ceiling() {
    // The old in-memory cache cost about 4.2 KB of a 64 MiB budget per domain row, so
    // activation failed near 15,800 mixed rows. Write well past that and activate.
    let rows: usize = std::env::var("ARTHUR_SCALE_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40_000);
    let (disk, store) = Disk::new();
    println!(
        "--- SCALE G: activation past the old ceiling ({rows} captures + {} objects) ---",
        rows / 2
    );
    let started = Instant::now();
    let mut milestones = vec![rows / 4, rows / 2, rows];
    milestones.dedup();
    let mut written = 0usize;
    for target in milestones {
        {
            let k = JournalKernel::activate_persistent(&store, Limits::candidate(), disk.anchor())
                .unwrap();
            while written < target {
                let cap = k
                    .write(|w| {
                        w.create_capture(CreateCaptureInput {
                            source: "text".into(),
                            content: text(written, 90),
                            project_id: None,
                        })
                    })
                    .unwrap();
                if written % 2 == 0 {
                    k.write(|w| {
                        w.record_distillation(
                            &cap.id,
                            vec![NewKnowledgeObject {
                                kind: "idea".into(),
                                title: format!("Idea {written}"),
                                body: text(written, 120),
                                source_start: 0,
                                source_end: 4,
                            }],
                        )
                    })
                    .unwrap();
                }
                written += 1;
            }
        }
        let (_k, ms) = timed(|| {
            JournalKernel::activate_persistent(&store, Limits::candidate(), disk.anchor()).unwrap()
        });
        let domain = count(
            &store,
            "SELECT (SELECT count(*) FROM captures)+(SELECT count(*) FROM knowledge_objects)+(SELECT count(*) FROM thought_revisions)",
        );
        println!(
            "captures={written} domainRows={domain} records={} heads={} bundles={} activateMs={ms:.0} dbMB={:.1} elapsed={:.0}s",
            count(&store, "SELECT count(*) FROM sync_records"),
            count(&store, "SELECT count(*) FROM sync_entity_heads"),
            count(&store, "SELECT count(*) FROM sync_bundles"),
            disk.db_bytes() as f64 / 1_048_576.0,
            started.elapsed().as_secs_f64()
        );
    }
}
