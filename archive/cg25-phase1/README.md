# CGv2.5 Phase 1 worktree: archived local evidence

Archive only. Do not merge. Historical files that existed only in the Phase 1 development worktree.
The code in this branch is the Phase 1 tip (4a78b4b); the integrated implementation is on `main`.

- `docs/architecture/cognitive-graph-v2/cleanroom-paused-2026-11-24/`: the owner-stopped clean-room
  qualification (40-idea test corpus, snapshots, scripts).
- `archive/cg25-phase1/tmp/`: working logs and test fixtures from the worktree's `.tmp/`.
- `archive/cg25-phase1/uncommitted-exporter.patch`: the then-uncommitted exporter test (since committed to `dev`).

Deliberately excluded: `.tmp/phase0c-backups-20261124/` (copies of application profile databases,
including a personal profile, with their local configuration). It is kept only on the owner's machine.

Files contain absolute local paths; keep this repository private. A pattern scan found no keys,
tokens or e-mail addresses.
