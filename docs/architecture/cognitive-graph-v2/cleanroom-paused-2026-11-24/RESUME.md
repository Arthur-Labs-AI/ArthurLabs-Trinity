# Owner-stopped clean-room qualification

Stopped via the real application Cancel analysis control on 24 November 2026. This is an incomplete live run, not final qualification or GUI acceptance. Do not resume inference until the owner asks.

The native profile and project are recorded in checkpoint.json. Preserve this profile, all completed work and all uncertain attempts. Resume through the same native application Connect All workflow; do not create another clean-room project or erase request/usage state. The owner may choose to investigate latency first.

The real v3 P4 JSON schema was rejected (HTTP 400, schema); local commit 12ac71b corrects the wire schema as version 4, preserves Policy 11, enforces selector uniqueness natively, and adds bounded recovery only for rejected v3 outcomes. Targeted regressions and the native graph suite passed (179 passed, zero failed, 19 ignored). A read-only saved-evidence exporter is uncommitted in verification_correctness_tests.rs and passed against 15 saved assessments.

Partial snapshot and independent reviews are retained here. Counts of admitted candidates exclude discovery entries that have only an exclusion reason. No final readiness verdict has been earned. Do not treat the failed baseline extraction as successful prevention of the three prior false contradictions.

The archived qualification branch contains the full saved-evidence inputs for these tools. This branch contains the scripts and aggregate checks.

## Reproduce reports from saved data

Run these Python 3.9+ commands from this directory. Set `ARTHUR_DB` to a saved
SQLite database, `ARTHUR_PROJECT` to the project ID recorded for that database,
and `RUN_DIR` to a new private directory outside the checkout.

```sh
python3 export.py --database "$ARTHUR_DB" --project "$ARTHUR_PROJECT" \
  --output-dir "$RUN_DIR/snapshot" --include-source-evidence
python3 pulse.py --database "$ARTHUR_DB" --project "$ARTHUR_PROJECT" --output-dir "$RUN_DIR/progress"
python3 status.py --database "$ARTHUR_DB" --project "$ARTHUR_PROJECT" --output-dir "$RUN_DIR/progress"
python3 usage.py --database "$ARTHUR_DB" --project "$ARTHUR_PROJECT" --output-dir "$RUN_DIR/progress"
```

Supply `--audit-dir` to include diagnostic categories and numeric usage from
`graph-generation-<project>.jsonl` in the same saved profile. The audit log is
optional. The usage script reports project-level accounting. The profile-wide
durable ledger lacks a project key, so its historical aggregate is retained only
in the checked-in usage record. For a WAL-mode database, use a consistent saved
copy that includes the necessary WAL state, or make an offline SQLite backup.

Exports open SQLite in read-only mode, read a consistent transaction and select
a single project. A completed export has a `project.json` manifest. Source
evidence contains the selected project's text and graph records and belongs
outside Git. Outputs are created exclusively so prior evidence stays intact.

For the historical campaign, point `SAVED_SNAPSHOT` at the archived full
snapshot. A new export is also suitable if it contains that same reference corpus.
Use `--reference-dir` on `evaluate.py` if the reference corpus has been relocated.

```sh
python3 integrity.py --snapshot-dir "$SAVED_SNAPSHOT" --project "$ARTHUR_PROJECT" --output-dir "$RUN_DIR/reports"
python3 evaluate.py --snapshot-dir "$SAVED_SNAPSHOT" --project "$ARTHUR_PROJECT" --output-dir "$RUN_DIR/reports"
python3 new-grounded.py --snapshot-dir "$SAVED_SNAPSHOT" --project "$ARTHUR_PROJECT" --output-dir "$RUN_DIR/reports"
python3 render-tables.py --snapshot-dir "$RUN_DIR/reports" --output-dir "$RUN_DIR/tables"
```

These commands process existing records. They do not resume analysis or make
provider calls.

Run the two-project isolation and read-only regression suite with
`python3 -B -m unittest -v test_qualification` from this directory.
