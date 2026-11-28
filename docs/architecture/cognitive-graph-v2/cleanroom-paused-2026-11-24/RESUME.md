# Owner-stopped clean-room qualification

Stopped via the real application Cancel analysis control on 24 November 2026. This is an incomplete live run, not final qualification or GUI acceptance. Do not resume inference until the owner asks.

The native profile and project are recorded in checkpoint.json. Preserve this profile, all completed work and all uncertain attempts. Resume through the same native application Connect All workflow; do not create another clean-room project or erase request/usage state. The owner may choose to investigate latency first.

The real v3 P4 JSON schema was rejected (HTTP 400, schema); local commit 12ac71b corrects the wire schema as version 4, preserves Policy 11, enforces selector uniqueness natively, and adds bounded recovery only for rejected v3 outcomes. Targeted regressions and the native graph suite passed (179 passed, zero failed, 19 ignored). A read-only saved-evidence exporter is uncommitted in verification_correctness_tests.rs and passed against 15 saved assessments.

Partial snapshot and independent reviews are retained here. Counts of admitted candidates exclude discovery entries that have only an exclusion reason. No final readiness verdict has been earned. Do not treat the failed baseline extraction as successful prevention of the three prior false contradictions.

The archived qualification branch contains the full saved-evidence inputs for these tools. This branch contains the scripts and aggregate checks.
