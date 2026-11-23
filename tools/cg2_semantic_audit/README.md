# Offline semantic audit harness

This fixed-project forensic tool reads the Muse40 project and compiles the repository's native retrieval module into a standalone ranker. It has **no network or provider code**. No command below opens the live app, updates relationships, resumes jobs or changes historical plans. Python uses the standard library; Cargo uses cached serde/serde_json dependencies in offline mode.

Run from the repository root. Keep snapshots outside the repository: the database backup contains all projects, though exported JSON is filtered to the requested project. `snapshot.py` refuses to replace an existing snapshot.

```sh
python3 tools/cg2_semantic_audit/snapshot.py \
  --database '/Users/kaloyannikolov/Library/Application Support/dev.kaloyan.arthur.arthurlabs/arthur.db' \
  --work /tmp/arthur-semantic-audit-reproduction
cargo build --offline --manifest-path tools/cg2_semantic_audit/Cargo.toml
python3 tools/cg2_semantic_audit/replay.py \
  --work /tmp/arthur-semantic-audit-reproduction --legacy \
  --binary "$PWD/tools/cg2_semantic_audit/target/debug/arthur-audit-replay"
cargo test --offline --manifest-path tools/cg2_semantic_audit/Cargo.toml
```

The replay reconstructs native index text from statements, anchors, context and qualifiers, and loads actual f32 vectors. It runs40 current focuses and40 historical reconstructions. Historical reconstruction removes source33's three claims and object vector for other sources, while source33's recovered plan sees the complete corpus. It intentionally excludes chronological CGv2 incident-edge expansion. Original discarded ranks were not retained: replayed ranks are reconstructed, not historical facts.

To regenerate measurements and evidence pages in a **separate** directory, copy the audited provisional reference first. The handwritten review notes are versioned in `audit_notes.py`; they are judgments, not generated ground truth. The report and provenance manifest are editorial records and are not overwritten by these commands.

```sh
mkdir -p /tmp/arthur-semantic-audit-reproduction/output
cp docs/architecture/cognitive-graph-v2/semantic-audit-2026-11-23/reference.json \
  /tmp/arthur-semantic-audit-reproduction/output/reference.json
python3 tools/cg2_semantic_audit/measure.py \
  --work /tmp/arthur-semantic-audit-reproduction \
  --out /tmp/arthur-semantic-audit-reproduction/output
python3 tools/cg2_semantic_audit/render.py \
  --work /tmp/arthur-semantic-audit-reproduction \
  --out /tmp/arthur-semantic-audit-reproduction/output
```

`measure.py` asserts its selection loop matches native default selection for all 40 focuses before computing alternate budgets. `render.py` asserts every retained projection/evidence citation exactly matches the UTF-8 source slice. `idea-pairs.csv` has all 780 unordered source pairs and distinguishes unselected/unresolved/negative/proposal coverage from semantic adjudication. Missing candidate selection is not a no_relation judgment.

Scenarios with different budgets/classifiable slots are discovery-only simulations. They provide no new classifier or verifier output, and do not predict accepted relationships or exact provider cost. Reference entries remain provisional single-reviewer source judgments until independently adjudicated.

## Remediation comparison

`--legacy` preserves the audited historical selection behavior using the frozen original native module. The default binary uses current production retrieval. The audit's `measure.py` expects legacy ranked results; use `compare.py` for before/after remediation metrics:

```sh
python3 tools/cg2_semantic_audit/compare.py \
  --work /tmp/arthur-semantic-audit-reproduction \
  --binary "$PWD/tools/cg2_semantic_audit/target/debug/arthur-audit-replay" \
  --out /tmp/arthur-semantic-remediation-results
```

This executes both native rankers on the same immutable current vectors, checks all six omitted reference targets are admitted, and emits before/after counts, bounded ranking traces and newly selected pair identities. It performs no inference. The comparison uses reference labels only after selection; no labels are passed to either ranker.
