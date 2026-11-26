# CGv2.5 GUI qualification (offline fixture)

Deterministic, offline, debug-only. No provider is contacted: the app is the Unix debug bundle built with
`--features cg2-ui-fixture` under the isolated identifier `dev.kaloyan.arthur.cg2journey`, whose provider endpoints
are compiled to `127.0.0.1:15492`. The loopback server `tools/cg2_ui_fixture.py --cg25` scripts Drex System One
labels, embeddings and Reasoner Contract answers from `tools/cg25_fixture_corpus.json` (synthetic sentences only).
These results make no claim about model quality. Production builds refuse the feature (`compile_error!`).

## Reproduce
```sh
# 1. seed an isolated profile (never an existing one); set ARTHUR_CG25_FIXTURE_FLAGS to override the flags
ARTHUR_CG25_FIXTURE_EXPORT="<HOME>/Library/Application Support/dev.kaloyan.arthur.cg2journey" \
  cargo test --offline --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib \
  --features cg2-ui-fixture export_cg25_application_journey -- --ignored
# 2. loopback fixture and the debug bundle (see application-integration.md for the bundle build)
python3 -B tools/cg2_ui_fixture.py --cg25
HOME=<HOME> "<Arthur Studio Connections QA.app>/Contents/MacOS/arthur"
```
Drive it with `tools/arthur_gui_ax.swift` (accessibility, window-scoped): Connections → Connect All → Run graph analysis.

## Results (debug fixture bundle)
| Check | Result |
|---|---|
| Reasoner Contract v2 | Persisted reasoner requests are `cg25.reasoner.luna.2` (v2 default); v2 status fields validated natively |
| All seven kinds | duplicates, extends, supports, derived_from (Agreed); contradicts, depends_on, supersedes (Possible, held: "needs an independent verifier, not configured") |
| Tiers | Related (similarity only), Possible (incl. Drex-disagrees case, shown as "Disagrees"), Agreed, Confirmed |
| Explicit acceptance / rejection | Confirm moved an Agreed relation to Confirmed; Reject removed a Possible one from the graph; both survived a restart |
| Evidence inspection | Panel shows tier, direction, Drex agreement, uncertainty, revisions, exact source quotes, Confirm/Reject |
| Progressive publication | Link count grew while phases advanced (Drex → evidence reasoner → …) |
| Persistence | Same tiers and decisions after restart; zero provider requests after restart or idle |
| Contract rollback | `reasoner_contract: 1` runs `cg25.reasoner.luna.1` with the same relations |
| Legacy CGv2 rollback | No `cg25` flags: legacy Luna System Two path, no `cg25_*` rows |

## Pipelined "incomplete sources" finding: root cause and fix
**Symptom.** With `pipelined` enabled, a 16-20 source run published every scripted relation but ended "Graph analysis
ended with incomplete sources" for 7-8 sources, and Connect All made no further progress.

**Root cause (scheduler ordering, not the semantic algorithm).** In cloud-embedding runs each source indexes only itself, in
its own job, then yields. The queue was meant to index the remaining sources before any plan is frozen, but it named only
the *first* unindexed source (`next_unindexed_source`). When that source was already leased, no lease had a preference, so
sources that had finished indexing started discovery against a mostly unindexed project. Their discovery attempts ended
partial (`partner_awaiting_index`, then `semantic_retrieval_incomplete`) and used the bounded three attempts (one was already
spent on the index yield) before the other sources were indexed. Exhausted jobs are terminal, so Connect All had nothing to retry.
Reproduced deterministically by `pipelined_native_cloud_run_completes_every_source` (15 of 20 stuck before the fix).

**Fix (`graph_v2_evolution.rs`, `graph_v2_index.rs`).** The lease query now receives every queued source that still needs
indexing (`unindexed_sources`, capped at 64). They are preferred, and while any exist only they, and sources still lacking
claims, are leased. The wait is bounded: a source that cannot be indexed ends its own three attempts and leaves the list.
No algorithm, contract, limit, batch size or accounting rule changed.

**Verification.** New native regressions: pipelined cloud run completes all 20 sources; cancel midway then resume never repeats a
reasoner dispatch (completion after a cancel is not asserted: see the separate finding, GitHub issue #9). Full native suite, CI settings: see the PR. Debug-fixture GUI, pipelined, 20 ideas:
"Graph analysis finished", 20/20 jobs completed, all 10 expected links (4 Agreed, 4 Possible, 2 Related), 59 reasoner requests
with no repeats, Connect All afterwards reports "All current sources have been processed." with zero new requests, Confirm/Reject
persisted across restart. Cancel stops dispatch immediately (request count unchanged after cancel).

## Separate finding, unchanged by this fix (not fixed)
Cancel with requests in flight, then Connect All, still leaves some sources incomplete: 11 of 20 with the fix, 17 of 20 on the
previous build (same scenario). The cause is durable pair ownership: an unresolved Drex System One attempt "remains with its
original owner" (`shared_pair_pending_or_requires_review`), and jobs that wait on it spend their attempts. Rows that look like
duplicate reasoner requests after a cancel are `{"dispatched":false,"failure":"cancelled"}` rows for requests never sent; the
fixture server served exactly as many requests as the ledger recorded as dispatched, so no request was paid twice. Changing pair
ownership is a design decision beyond this remediation.
