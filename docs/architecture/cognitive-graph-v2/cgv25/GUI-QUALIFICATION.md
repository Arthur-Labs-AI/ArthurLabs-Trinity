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

## Finding (not fixed; algorithms are frozen)
With cross-source pipelining enabled (`pipelined`), a 16–20 source run publishes every scripted relation but ends
"Graph analysis ended with incomplete sources" for 7–8 sources (`partner_awaiting_index` / `semantic_retrieval_incomplete`
after three attempts, then no further progress on Connect All). Without `pipelined`, all sources complete. Owner decision needed.
