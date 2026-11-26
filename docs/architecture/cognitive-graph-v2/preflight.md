# P0 architecture gaps

Inspected base `56a2e6c415664b5c674df295a90bf58ce484f8f9` on `feature/congnitive-graph-v2`. The starting checkout was clean. The attached specification is the architecture reference. The pasted P0 scope authorizes only baseline, contracts and benchmark work.

| Boundary | Existing implementation | v2 gap and reusable boundary |
|---|---|---|
| Semantics | `graph/semantics.rs` and `packages/contracts/cognitive.ts` describe object relations including `related_to` | Separate native, versioned claim ontology. TS graph wire types can change when v2 gets IPC. |
| Discovery | `graph/discover.rs` uses lexical IDF, Recall opt-in, neighbors and recency padding, up to 8 ranked + 4 neighbors | Reuse project filters and study lexical normalization. Build independent Graph retrieval and tune budgets in P2. Recall consent, vectors and similarity floor are Recall-specific. |
| Decision and admission | `graph/integrate.rs` and `graph/verify.rs` use proposal, two reversed-order verifier passes, and conservative admission | Retain explicit endpoint direction and stale-write protection. Claim evidence, S2 authority and audits require new contracts and later gates. |
| Events | `graph/integration.rs` consumes `ChangedKnowledge`, tracks attempts and uses current-revision checks. Auto integration defaults off. | Reuse authoritative notifications, revision snapshots and compare-and-set pattern. Backfill, revocation, moves and durable partial coverage need explicit handling. |
| Storage | Native SQLite schema 12. `storage/project_store.rs` and `storage/relation_store.rs` route authoritative writes through `journaled_write`, backed by `storage/journal`. Existing relations have canonical symmetric endpoints and origin. | Reuse journal boundary and origin protections. Future config, claim projections, claim-edge evidence, history and protections need a schema/reducer/sync review. |
| Project entry | `commands/projects.rs`, `src/client/tauri-ipc.ts` and `storage/project_store.rs`. Inbox is reserved and active-project fallback. Object moves preserve ID, provenance and revision. Capture moves leave distilled objects in place. | Atomic create + embedding selection across IPC and native writer in P1. Move events must carry membership change even when revision ID is stable. |
| Adapters | Existing embedding and chat providers supply transport patterns and secure credential sources. | Keep graph capabilities provider-neutral with separate consent. Keep Cognitive Recall and TypeScript Memory independent. |
| Benchmark | `graph/integration_bench.rs` exercises the unchanged native pipeline with label-aware doubles and has opt-in live targets. | Keep pinned historical corpus and pair it with a common-six comparison in future live runs. Add standalone multilingual gold, explicit predictions and exact direction/evidence scoring. |

## Project contract for later phases

Agreed invariants are one immutable embedding-space identity and one active graph index per project, with project-local inference and no swap or cross-project discovery. Selection is explicit and may be local or cloud. A same-space rebuild repairs the index. Availability, consent and decision-provider selection can change independently.

Recommended design for P1 is to create active normal projects with their embedding selection in one authorized journal transaction. Reserved Inbox can continue receiving captures before Graph onboarding with Graph paused until explicit Inbox selection. Archive pauses graph work and restore reuses the locked model. Moves must invalidate source-project membership and inferred edges, preserve original content and history, then schedule destination-space indexing. A manual edge that would become cross-project requires explicit human resolution. P1 must settle journal/sync representation and the move-conflict UX before enabling these paths.

Embedding selection, calibration, audit rates, budgets and provider defaults require benchmark evidence. P0 selects no values for them.
