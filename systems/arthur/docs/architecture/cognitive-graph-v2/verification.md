# P0 verification and P1 readiness

## Verification

| Check | Result |
|---|---|
| Original v1 graph at base | PASS · 210 tests, 6 ignored |
| Native Graph, Storage and Cognitive Recall after P0 | PASS · 808 tests, 23 ignored |
| P0 standalone ontology, claims, decisions, corpus and scoring | PASS · 14 tests |
| Standalone CLI | PASS · all three split manifests validated together and a development smoke report asserted retrieval, confusion and `NOT_RUN` output |
| Studio client | PASS · 645 tests across 49 files, TypeScript check and production build |
| TypeScript architecture | PASS · 88 tests |
| TypeScript Memory | PASS · 82 tests |
| Live v1 quality, live v2 quality, model calibration, authorized provider spend and live same-corpus comparison | NOT_RUN · no authorized budget and v2 inference belongs to later phases |
| Ignored native tests | NOT_RUN · opt-in provider calls, scale/diagnostic targets, generators or acceptance targets requiring real databases/platform setup |

Commands for the native regression tests, in addition to the [baseline](baseline.md) and [benchmark](benchmark.md) commands.

```sh
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib -- graph:: storage:: recall::
npm run arthur:check
npm run test:architecture
node --disable-warning=ExperimentalWarning --experimental-test-isolation=none --test "dist/tests/memory/*.test.js" dist/tests/unit/memory_units.test.js
```

The native build emits existing warnings. The Studio bundler reports its existing chunk-size warning. The standalone target keeps P0 out of Tauri command registration and app startup. Existing v1 production graph code, native SQLite schema and journal authority, Recall and TypeScript Memory were outside the change. Tests used in-memory or isolated fixture stores. The attached full design was copied verbatim.

## P1 verdict — CONDITIONAL GO

The seven-kind ontology, source-revision contracts and independent S2 evidence gate are ready for P1. The reproducible baseline and the offline corpus loader/scorer establish the foundations for later measurement. The seed supports contract testing only. Independent human review of contentious labels, broader project scenarios, native/live adapter alignment, and authorized measured quality and cost remain requirements for later comparative or release gates.

P1 implementation order

1. Map atomic project creation and Graph config onto the schema-12 journal/reducer and sync paths. Decide how config and projections are represented across devices and establish rollback/fault tests. Confirm the paused Inbox onboarding and manual-edge move conflict policy before enabling any project Graph path.
2. Define provider-neutral embedding capability descriptors and preflight availability, dimensions and the explicit local/cloud consent boundary. Persist one immutable selection for each normal project in the same authorized transaction as creation. Test rollback, unavailability, consent revocation and immutability.
3. Update the native command and TS client contracts together, including mobile consumers and the reserved Inbox. Test startup with Inbox Graph paused, explicit immutable selection, archive and restore.
4. Implement the internal revision-keyed claim projection behind an injectable extraction capability. Validate title/body source spans and mandatory qualifiers, check revision and membership at write time, and surface partial or failed extraction. Add project-local queries. Test one/five/conditional, reported speech, UTF-8, fabricated anchors, stale revisions and move behavior.
5. Re-run the P0 regression suite against the P1 boundaries. Before P2, verify that every activated project has a compatible locked selection and that incomplete or stale claim projections cannot be treated as complete. Carry ranking, auditing, final graph admission and release quality work into their assigned phases.
