# Arthur Studio — Cognitive Graph v2

**Complete Product, Semantic, Algorithmic, Engineering, Security, and Verification Specification**  
**Status:** Design baseline for implementation; no code changes authorized by this document alone  
**Version:** 2.0.0-draft.1  
**Date:** 2026-11-16  
**Scope:** Arthur Studio native Cognitive Graph only; NOT Cognitive Recall v2 or TypeScript Memory Engine v2  
**Primary language:** Bulgarian discussion; precise English identifiers/contracts for engineering  
**Target:** model-agnostic, claim-aware, evidence-grounded, project-local graph of relationships between Knowledge Objects

> **Interpretation rule:** This document distinguishes **AGREED** (directly settled in the architecture conversation), **RECOMMENDED** (implementation-ready default filling in an underspecified detail), **BENCHMARK-SELECTED** (a parameter to tune on measured evidence), and **FUTURE / OUT OF SCOPE**. Recommended implementation choices are not falsely presented as previously agreed facts. All numeric targets are proposed gates, not achieved measurements.

---

## 0. Executive decision record

| ID | Decision | Status |
|---|---|---|
| D01 | Full rewrite of the Cognitive Graph relation-discovery and verification algorithm; not a rewrite of Arthur Studio itself | AGREED |
| D02 | Preserve domain distinction: Knowledge Object is user-visible; claims are internal analytic atoms | AGREED |
| D03 | Adaptive claim extraction: one claim if there is one assertion; five claims if there are five independently meaningful assertions | AGREED |
| D04 | Preserve conditions, modality, negation, time, scope, actors and source evidence; no meaning-changing splitting | AGREED principle; contract RECOMMENDED |
| D05 | Explicit typed relation ontology, precise tests, exclusions, directions, and counterexamples | AGREED |
| D06 | Proposed v2 ontology: `duplicates`, `extends`, `depends_on`, `contradicts`, `derived_from`, `supersedes`, `supports` | AGREED in follow-up as working baseline |
| D07 | Generic `related_to` is not an automatically Verified logical edge; thematic similarity may remain a discovery hint | AGREED |
| D08 | Relation inference at claim level; aggregate/present links at Knowledge Object level, permitting multiple distinct supported relations between the same two objects | AGREED |
| D09 | Candidate discovery is hybrid: semantic embeddings + lexical/BM25 + graph neighborhood/context | AGREED |
| D10 | Discovery is project-local; no cross-project relation discovery in v2 | AGREED |
| D11 | Adaptive candidate budget, favoring discovery recall over early filtering precision | AGREED |
| D12 | Model-agnostic execution: local and/or cloud models via capability contracts | AGREED |
| D13 | One **immutable embedding model selection per project**, chosen at project creation/onboarding, with one active graph embedding index for that project | AGREED |
| D14 | No embedding-model swapping/migration/reindex dual-writing UI in this version; no automatic replacement when unavailable | AGREED |
| D15 | System One fast classification; escalate uncertainty/complexity to stronger System Two | AGREED |
| D16 | On semantic disagreement, System Two is the authoritative **model judgement**, but cannot override evidence/structural gates | AGREED |
| D17 | Random and risk-stratified audit of confident `no_relation` predictions through System Two | AGREED |
| D18 | Suggested / Verified / Rejected lifecycle; supersession/invalidation is also tracked | AGREED |
| D19 | User-authored edges and human rejections must not be silently overwritten or re-created | AGREED |
| D20 | Graph Evolution rechecks impacted relations on substantive idea revision, preserves history | AGREED |
| D21 | Optimize **quality and cost**, not latency; background processing and budget controls | AGREED |
| D22 | Existing private test projects need **no data migration** to v2; no active customers | AGREED |
| D23 | Cognitive Graph embedding index is logically separate from Cognitive Recall and TypeScript Memory Engine | AGREED |
| D24 | Local first, cloud only when explicitly permitted; Automatic/Local Only/Cloud Only routing choices | RECOMMENDED presentation of agreed model agnosticism/privacy intent |
| D25 | Candidate local models: Qwen3-Embedding-0.6B, Qwen3-Embedding-4B; cloud example OpenAI embedding; System One Nox-4B/Lux-9B or Drex Max v1.1; System Two provider-configurable reasoning model | CANDIDATES, not imposed dependencies |
| D26 | Deterministic validators are the final gate for schema, scope, identity, source offsets, current revision, user protections, not semantic truth alone | AGREED principle |
| D27 | No global latency SLO as primary objective; retain timeouts and bounded resource consumption | AGREED |

**Normative priority:** Evidence integrity and user decisions > project isolation and privacy > semantic quality > cost > latency. Cost affects adaptive routing; it must never silently force unverified decisions into Verified status.

---

## 1. Purpose and non-goals

### 1.1 Why a rewrite

The current Cognitive Graph can miss meaningful relations and has a restricted automatic-candidate window. This project creates a higher-recall, independently verified, semantically precise relationship graph that continuously responds to edits. The objective is **correct, justified relations per unit cost**, not raw edge count or superficial semantic similarity.

**User-visible questions:**

- What precisely depends on what?
- Which requirements/decisions contradict each other, and under what conditions?
- Which concept extends another, is duplicated, replaces it, derives from it, or supports it?
- What textual evidence produced the judgement?
- Which relationships changed after editing a thought?
- Which suggestions are uncertain and need user attention?

### 1.2 Definition of success

1. Find a materially larger fraction of human-annotated valid relations than v1 (including Bulgarian, difficult negative cases, long multi-claim ideas), without unacceptable Verified false positives.
2. Never generate a cross-project edge in v2, bypass source/revision validation, change a user-authored edge, or silently send private text to cloud.
3. Show explicit lifecycle and stage diagnostics; no “completed” result that disguises failed analysis as `no_relation`.
4. Portable Rust abstraction over selected local and cloud model providers.
5. Cost measured per **correct** Verified relation and per analyzed Knowledge Object, alongside false negatives and coverage.

### 1.3 Explicit exclusions

- Cognitive Recall v2 / Ask Arthur answer search and grounded answer-generation redesign.
- TypeScript `src/memory/` RAG and deduplication rewrite.
- Cross-project graph edges, cross-project search, or per-target-project query-vector strategies (documented as future design only).
- User-facing switching of a project's embedding model; concurrent embedding spaces and seamless migration.
- Migration of legacy test project data or production support for v1 edge semantics. **Do not imply permission to erase databases**; use isolated fresh v2 test projects/databases and explicit opt-in destructive test cleanup only.
- Automatic generation/editing/approval of original ideas by this graph; Graph Evolution updates **relations**, not the Knowledge Object text. Existing separate Thought Evolution functionality remains independent.
- Exact provider/model default chosen without bench data; number of local models required, inference/runtime implementation (MLX vs llama.cpp) should remain pluggable.
- Semantic identity/matching of people; no external web research by the graph unless separately authorized in another feature.

### 1.4 Source-of-truth boundaries

1. Original Knowledge Objects, current revision IDs, body/title, existing provenance, and user changes are authoritative.
2. `claims` are **derived projections**, never independently editable user objects.
3. A relation is about two distinct Knowledge Objects and is backed by specific claims on them.
4. Source/capture provenance is **not** `derived_from`. That kind means conceptual inferential origin **between two Knowledge Objects**.
5. Model output is untrusted data; domain rules and user controls are authoritative.

---

## 2. Baseline: inspected code and known limitations

The design was prepared with inspection of `Kaloyan3D/A.R.T.H.U.R` on its default branch, indexed at commit `8a4a6bb815d0950b2e625b52f0c8fb0f82c55690` (2026-11-04). **Codex must first inspect the actual target worktree/branch and revalidate every path and invariant**; code may have changed.

| Area | Observed starting point | Action for v2 |
|---|---|---|
| `apps/arthur/src-tauri/src/graph/semantics.rs` | Seven kinds: `related_to`, `extends`, `depends_on`, `contradicts`, `derived_from`, `duplicates`, `supersedes`; rubric includes `test`/`not_instead` | New versioned ontology; replace `related_to` with `supports`; new claim-level semantics |
| `graph/discover.rs` | Project-local lexical IDF; semantic depends on consented `RecallService`; graph neighbors; recent-object padding. At most 8 ranked + 4 neighbors = 12 | Independent graph embedding index; BM25; claim-level & object-level retrieval; adaptive budget |
| `graph/prompt.rs`, `graph/verify_prompt.rs`, `graph/verify.rs`, `graph/integrate.rs` | Proposal + two reversed-order verification requests; conservative unanimity and relation rules | System One/System Two/negative audit/evidence verification; retain robust direction and stale-write protections |
| `graph/integration.rs` | `ChangedKnowledge` event and ledger; revision-stale guard; retries; automatic integration default OFF; no backfill | Revision-aware state machine, first-index/build and backfill, distinct completed/partial/failed statuses |
| `graph/diagnostics.rs` | Privacy-safe stage counters and outcome codes | Extend metrics, negative audits, cost/coverage, sample-safe diagnostics |
| `storage/relation_store.rs` | SQLite graph edges, canonical symmetric storage, directional edges, `origin` model/user/system, integrity | Claim-level evidence and lifecycle; protect user origin |
| `packages/contracts/cognitive.ts` | Existing TS relation kinds and caps; 40 candidate manual, 20 proposals, 3 normal provider requests | Versioned TS contract migration, avoid mismatched Rust/TS kind sets |
| `providers/embed.rs` | OpenAI `text-embedding-3-small` with 512 dimensions; `EmbeddingProvider` trait and model-key scheme | Reuse low-level transport pattern where useful, **not** Recall's embedding rows/index/permission |
| `recall/` | Opt-in semantic Recall, cosine threshold calibrated for specific OpenAI vector space | No dependency of Graph recall coverage on Ask Arthur consent; never reuse its threshold blindly |
| `storage/project_store.rs` | Projects and special Inbox; ability to move captures/objects; archived projects | Project-scoped graph config; explicit Inbox + move lifecycle rules |
| `graph/integration_bench.rs` and architecture docs | Scripted E2E and real-provider benchmark harness; current known gaps | Reuse harness *ideas*, extend with independent gold datasets; don't count fakes as model quality |

Relevant repo pointers:

- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/apps/arthur/src-tauri/src/graph/semantics.rs`
- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/apps/arthur/src-tauri/src/graph/discover.rs`
- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/apps/arthur/src-tauri/src/graph/integration.rs`
- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/docs/architecture/m047a-automatic-graph-integration.md`
- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/docs/architecture/m047a-automatic-connections-diagnosis.md`
- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/apps/arthur/src-tauri/src/providers/embed.rs`
- `https://github.com/Kaloyan3D/A.R.T.H.U.R/blob/main/apps/arthur/src-tauri/src/storage/project_store.rs`

**Existing historical benchmark, not a v2 claim:** v1 documents report stringent, variable multiclass precision/recall and missing `supersedes`/Bulgarian cases; automatic integration was explicitly experimental and not quality-validated at a broad production gate. Run old harness on a pinned corpus to produce a reproducible same-hardware/provider baseline. Do not extrapolate 1-run favorable scores.

---

## 3. Logical architecture

```text
Knowledge Object created/revised
            │
            ▼
(0) Snapshot + project scope + permission validation
            │
            ▼
(1) Adaptive Claim Understanding ──► immutable per-revision claims + source anchors
            │
            ▼
(2) Hybrid Candidate Discovery
    object/claim semantic vectors  +  lexical BM25/FTS  +  graph neighborhood
            │
            ▼
    adaptive fusion / recall audit / budget controller
            │
            ▼
(3) System One: classify candidate claim pairs
           ├── confident, supported ──────────────────────┐
           ├── uncertain / important / hard ─► System Two │
           └── confident no_relation ─► audit sample ─► S2│
                                                        │
(4) Authoritative semantic judgement / candidate evidence│
            ◄───────────────────────────────────────────┘
            │
            ▼
(5) Evidence + ontology + direction + revision + scope validation
            │
            ▼
(6) Verified / Suggested / Rejected with auditable history
            │
            ▼
(7) Aggregate relation view between Knowledge Objects
            │
            ▼
(8) Graph Evolution: reevaluate impacted edges on edits/rejections
```

All ML calls go through capability adapters and privacy/cost gates. The native domain layer owns project membership, revision checks, edge identities, evidence grounding, and persistence. No AI provider may write directly to the authoritative graph.

---

## 4. Formal relation ontology v2

### 4.1 Canonical ontology, directions, and no-relation

**Accepted relation kinds:**

| Kind | Direction | Meaning | Necessary test | Invalid when / confusion guard |
|---|---|---|---|---|
| `duplicates` | symmetric | Materially equivalent assertion/intent under same relevant conditions | Would keeping both claims add no material new proposition? | One adds important conditions/detail (`extends`); shared topic only |
| `extends` | A→B | A preserves the essential meaning/purpose of B and adds substantive detail, scope or specialization | Is A defensibly “B, plus specific information” without changing B's essential claim? | A merely enables B, A depends on B operationally, or A is an independent conclusion |
| `depends_on` | A→B | A has B as a **necessary** prerequisite for execution, validity or required context | If B is absent/false/unperformed, can A still be valid/executed as stated? If yes, no necessary dependency | B only facilitates/suggests/supports A; plausible architecture preference alone isn't necessity |
| `contradicts` | symmetric | Claims cannot both be true/obeyed within compatible subject, scope, time, conditions and modality | Is there a demonstrable incompatible proposition in the shared applicable world? | Different versions/times, conditional guards, priorities, cancellation or mere difference |
| `derived_from` | A→B | Content of A is a conceptual deduction/decision explicitly or strongly grounded in B's conclusion/finding | Does A logically or explicitly follow **from B**, as opposed to merely sharing a subject? | Source capture lineage, enabling infrastructure, coincidentally matching content |
| `supersedes` | A→B | A explicitly replaces/retires B as currently governing position or plan | Is there evidence of replacement plus direction, not merely later timestamp? | Both still active, vague update, mere cancellation with no replacement |
| `supports` | A→B | A offers specific evidence/argument increasing justification for B, without necessarily proving B | Can a particular observation, test, result or rationale in A substantively support B? | Mere agreement without evidence; A is an implementation prerequisite; circular self-assertion |
| `no_relation` | no edge | None of the above is sufficiently established | No kind passes required predicates | It is a *classification output*; not a persistent graph kind |

`related_to`: **not** automatically Verified in v2. A thematic/similarity suggestion may be presented as UI discovery metadata, never as a logically verified relation. Do not silently map failed typed claims to `related_to`.

### 4.2 Canonical directions

- `A extends B`: A is more detailed/specific; B remains the base assertion.
- `A depends_on B`: A is dependent; B is required prerequisite.
- `A derived_from B`: A is inferred/concluded/decided using B.
- `A supersedes B`: A is the replacement; B is previous current state.
- `A supports B`: A is evidence/rationale; B is the supported proposition.
- Symmetric kinds have a canonical stored endpoint ordering by stable IDs **solely for uniqueness**, not semantic precedence.
- No self-edge between claims belonging to the same Knowledge Object in the persisted object graph. Internal claim-to-claim consistency can be diagnostic, not a Knowledge Object edge.

### 4.3 Semantic precedence and coexisting relations

**Important refinement:** Do **not** enforce a simplistic global kind priority such as “duplicates then supersedes then contradicts” across all claim pairs. The types describe partly orthogonal predicates. A supports B and A derived_from B may occasionally both be defensible under distinct evidence, but we require one **primary** relation for a specific claim-pair in v2 to prevent contradictory labels. A separate claim pair between the same two Knowledge Objects may have a different primary kind.

**Recommended classification rule:**
1. Test all seven predicates and `no_relation` under scope/time/conditions.
2. If a subtype is genuinely more specific in the same semantic dimension, prefer its typed kind (`duplicates` over mere `extends`; `supersedes` over simultaneous-current `contradicts` when explicit replacement is proven).
3. When two non-subtype kinds remain plausible on the same claim pair, escalate to S2 for disambiguation; if both truly apply and are important, record an explicit **unresolved multi-label hypothesis** as Suggested, not a randomly selected Verified type. A future ontology may support multi-label atom pairs after validation.
4. Multiple distinct claim pairs may yield `contradicts` **and** `extends` between the same two Knowledge Objects. Never collapse them into a single ambiguous edge.

### 4.4 Scope, time and modal logic are first-class

For each claim, classify at least:

- Subject/actor/entity, action/predicate, object/value; polarity/negation.
- Modality: fact, assertion, plan, desire, requirement, prohibition, possibility, question, hypothesis.
- Conditions (`if`, `unless`, `only when`), exception clauses, quantifiers (`all`, `some`, `only`), scope/environment and time validity.
- Explicit uncertainty or reported source (“someone claims”), not assertion by writer.
- Status/temporality: active, proposed, abandoned/cancelled if text directly says so; do not infer from recency.

**Contradiction guard:** “App works offline when the network is unavailable” versus “App syncs to cloud when online” is not a contradiction. “Must use local storage” versus “May optionally sync encrypted metadata” is not necessarily contradictory. Separate facts from proposals; two alternatives being considered are not automatically mutually binding decisions.

**Necessary-dependency guard:** A choice of implementation B is *not* proof that B is universally required by feature A. Only the claim's stated design/constraints can establish necessity.

**Supersession guard:** “Project is postponed” ≠ “project is canceled” ≠ “proposal is replaced”. Model `supersedes` only for identifiable replacement. Cancellation without replacement can instead invalidate affected edges as a lifecycle event; it does not create a fake `supersedes` edge.

**Support guard:** “Test reports 0 network requests in tested scenario” supports “this scenario did not require network”; it does not prove “all network calls are impossible forever.” Preserve evidence scope.

### 4.5 Valid/invalid example matrix (gold seed)

| Text A | Text B | Expected primary | Rationale |
|---|---|---|---|
| “Keep data only on device” | “Always send full data to third-party storage” | `contradicts` | Same always/only scope incompatible |
| “Offline-first app; encrypted sync when available” | “Offline-first app” | `extends` A→B | A retains core and adds sync detail |
| “Publish application after mandatory security review” | “Complete mandatory security review” | `depends_on` A→B | Explicit prerequisite |
| “Test showed local mode uses 0 requests in run X” | “Local mode works without the network for scenario X” | `supports` A→B | Experimental evidence tied to scope |
| “Use blue logo, replacing old green logo” | “Use green logo” | `supersedes` A→B | Explicit replacement |
| “Use PostgreSQL, replacing SQLite” | “Use SQLite” | `supersedes` A→B | New policy replaces old, not concurrent contradiction |
| “Store locally” | “Keep information on device” | `duplicates` | Equivalent with same conditions |
| “Choose model X based on evaluation Y” | “Evaluation Y shows model X wins on metric Z” | `derived_from` A→B | Explicitly derived decision; caution about other factors |
| “Buy paint” | “Buy bread” | `no_relation` | Shared verb only |
| “Sync to cloud if online” | “Work offline if disconnected” | `no_relation` or separate specific typed link only if text establishes it | Different conditions; do not fabricate contradiction |
| “Implement optional cache” | “Improve performance” | `no_relation` | No necessary dependency, only potential help |
| “Mobile app needs internet all the time” | “Mobile app works entirely offline” | `contradicts` | Same app/time with incompatible requirements |
| “Project starts next month” | “Project starts this month” | Depends on shared time reference and currentness; otherwise Suggested | No dates or common temporal scope = unsafe certainty |

**Counterfactual tests:** For every directional label generate an A↔B swapped case; the kind's direction must reverse. Include negatives that share the exact same keywords, Bulgarian paraphrases, mixed Bulgarian/English technical terms, hypothetical plans, negated assertions and disjoint conditions.

### 4.6 Ontology versioning

`ontology_version = "cg2.ontology.1"` stored with classification and persisted edges. Changing definitions requires a new version and re-evaluation of affected model edges. A prompt/provider rename is not necessarily an ontology change; semantic criteria changes are.

---

## 5. Adaptive Idea Understanding and claim extraction

### 5.1 Functional contract

For each current Knowledge Object revision, generate **N atomic claims**, where N is semantic, not hard-coded. N=1 for one independently meaningful proposition; N=5 when five separate testable propositions exist. Empty, ambiguous, question-only, title-only, or non-propositional text may legitimately generate **zero asserted factual claims** and/or a question/hypothesis representation. Do not invent content to reach one claim.

**Atomic means independently evaluable, not blindly sentence-split.** Keep logical conditionals and exceptions attached; split a conjunction only when each part can independently be true/false/required without changing intended scope. An idea's title may establish subject/context; use title+body together.

### 5.2 Suggested claim structure

```json
{
  "claim_id": "stable-generated-id",
  "object_id": "object-uuid",
  "revision_id": "revision-uuid",
  "project_id": "project-uuid",
  "claim_index": 0,
  "statement": "Mobile app must work without network access",
  "original_span_refs": [
    {"field": "body", "start_utf8": 0, "end_utf8": 58}
  ],
  "context_span_refs": [],
  "subject": "mobile application",
  "predicate": "works_without",
  "value": "network",
  "polarity": "positive",
  "modality": "requirement",
  "quantifiers": [],
  "conditions": [{"text": "when there is no network", "span_refs": []}],
  "time_scope": null,
  "spatial_or_system_scope": "mobile application",
  "epistemic_status": "asserted",
  "extraction_status": "validated",
  "extraction_version": "cg2.claims.1"
}
```

JSON above is a **shape example**, not authoritative schema syntax. Exact span contents must match the real stored UTF-8 bytes; field offsets must be validated. `statement` may normalize Bulgarian to English for illustration only if multilingual model semantics warrant it; **the original Bulgarian text and source span remain canonical**. Prefer preserving original language in production.

### 5.3 Source spans and cross-claim guards

- Source spans refer to the **current authoritative revision** title/body, not a capture index or an earlier revision.
- Use UTF-8 byte offsets on canonical persisted text; convert explicitly to JS string indexing in UI. Verify substring equality/hashes. Disallow invalid/overlapping/conflicting anchors unless multiple claim references intentionally share source text.
- Ensure each material assertion and qualifier is covered; no hallucinated claims, omitted negation, or silent quantifier changes.
- Conditional, multi-sentence premises may require multiple disjoint original spans and a broader context span.
- Store a `claim_group_id`/context dependency when otherwise atomic claims rely on shared antecedents. A claim never gets evaluated outside mandatory context.
- Verify extraction completeness and fidelity; if partial/invalid, mark `extraction_partial`, retain raw object-level retrieval, and send unresolved cases to stronger extraction/repair before asserting complete.
- Use deterministic checks for offset validity and coverage, with model-assisted semantic faithfulness check where necessary. Don't pretend offsets guarantee entailment.
- Stable claim IDs are scoped to revision or content fingerprint. Do not silently reuse an ID across semantically changed revisions; align old/new claims via explicit reconciliation for Evolution.

### 5.4 Change detection

Hash normalized source text plus title, extraction algorithm version, model identifier/template and ontology compatibility. If authoritative text unchanged, reuse valid extraction and embeddings. If revision changed, generate new claims or reuse unchanged ones only when source evidence and condition scopes remain valid. Revision lineage remains authoritative.

### 5.5 Claim quality tests

- Exactly one atomic statement → one claim.
- Five independent requirements → five claims.
- Five clauses comprising one conditional proposition → **do not split away the conditions**.
- “Not all requests need cloud” retains “not all” and cannot become “no requests need cloud.”
- “Alice says X” is a reported claim, not Arthur's assertion that X is true.
- “Should we use SQLite?” is a question; not a confirmed decision.
- Missing/unanchored/contradictory extraction never quietly counts as successful indexing.

---

## 6. Project-scoped immutable embedding configuration and onboarding

### 6.1 Model-agnostic principle

The **algorithm** depends on `EmbeddingProvider` capability and validated output, not a vendor or model name. Machines unable to run local ML can select cloud embeddings and cloud classifiers. Powerful machines can choose local models. Mixed local embeddings + cloud decision/reasoning is allowed when permissions permit. The fast/strong decision model can be changed without altering the embedding index.

### 6.2 New-project onboarding

**Required step: Cognitive Graph Embedding Model**

Display clear options with provider, model, local/cloud classification, download/storage, hardware/RAM expectation (if known), API billing (if cloud), privacy implications, availability test, and **irreversible project-level selection** after creation. Suggested UI copy:

> **Choose your project's embedding model.** Arthur will use it to find possible connections. This choice is locked after you create the project. Local models process text on your device; cloud models send the permitted text to the selected provider. You can change your decision/reasoning models later.

The pre-creation validation checks provider availability, model/capability compatibility, embedding dimension and credential authorization (cloud). On a local backend, check that runtime/model is usable; download only with user awareness. Don't charge for hidden test traffic beyond disclosed minimal validation where applicable.

**Atomic creation requirement:** create project and its `GraphEmbeddingConfig` as one logical committed operation. If validation or persistence fails, never leave an active normal project with a silently missing/incomplete model selection.

### 6.3 Immutable configuration record

```json
{
  "project_id": "...",
  "graph_embedding": {
    "provider_id": "openai|local-mlx|local-gguf|...",
    "model_id": "provider-model-identifier",
    "model_revision": "optional-provider-verified-build-or-digest",
    "dimensions": 512,
    "input_template_version": "cg2.embedding.1",
    "distance_metric": "cosine",
    "index_version": 1,
    "chosen_at": "2026-11-16T00:00:00Z",
    "immutable": true
  },
  "cloud_embedding_consent": false,
  "initialization": "pending|ready|failed"
}
```

`provider_id`, `model_id`, representation settings and dimension form an **embedding-space identity**, but **no swap engine** is built. That identity exists simply to reject mismatched vectors and accidental provider substitution. Credentials are referenced indirectly from secure credential storage, never copied into project rows or reports. Consent can be revoked; revocation stops future cloud calls without unlocking/replacing the model. Availability is separately tracked.

### 6.4 One active project graph embedding index

- Dense vectors for current object projection and current claims; lexical indexes maintained separately. The physical schema may store object- and claim-level rows in one table or separate tables.
- Model output validation: correct dimension, finite values, supported normalization, empty input behavior, rate-limit/backoff handling; no vector-space mixing.
- Full initial indexing for each new project, then incremental reindex of changed/current revisions. For graph index corruption, permit **rebuild with the same locked embedding model**; that is repair, not model swapping.
- If model unavailable: do not silently substitute another model; continue permitted lexical/graph candidate signals and mark semantic coverage incomplete; do not present that degraded run as a complete no-relation finding.
- A previous Recall `text-embedding-3-small` index does **not** automatically become the Graph index and its cosine threshold must not be inherited.

### 6.5 Inbox and moving objects (must address before implementation)

The existing app has a reserved **Inbox** and permits moving Knowledge Objects/captures across projects. Per-project immutable models make this a real compatibility issue even though **cross-project edges are forbidden**.

**Recommended v2 policy:**

1. Define a reserved Graph embedding choice for Inbox at fresh v2 installation, using explicit onboarding before semantic graph indexing of Inbox contents. Treat Inbox as a special project with locked selection thereafter; no hidden cloud upload of Inbox data.
2. Moving a Knowledge Object A→B does **not** compare A vectors across spaces. In one consistent move workflow: remove A's project-A graph-index membership, invalidate/tombstone A's project-A inferred edges, and enqueue re-embedding using **B's locked embedding model**. Keep object/revision data and user-authored history safe. No cross-project active edge may survive.
3. Moving into an archived project is disallowed per existing domain rules; archiving an entire project pauses graph work and disallows new automatic edges. Restoring resumes using its locked model.
4. Revalidate any legacy manual edge with endpoints separated by a move; **do not silently delete it**. Present move-blocking conflict or explicit human resolution if it violates new project-local edge invariants. No hidden cross-project edge introduced.
5. Copying vs moving projects/objects follows the same no-mixed-spaces rule; duplicate across projects is two independently indexed projections.
6. Project rename does not change embedding; changing decision/reasoning model does not change embedding.

This rule set is not a user-approved historical edge-move migration requirement; it is a **necessary engineering completion** of their agreed per-project immutable choice. Codex must map it to the actual project move/write journal and ensure atomic domain safety.

### 6.6 Candidate model catalog, not hardcoded dependencies

- Local embeddings: Qwen3-Embedding-0.6B (first light candidate), Qwen3-Embedding-4B (quality challenger), BGE-M3 (retrieval alternative).
- Cloud embeddings: OpenAI `text-embedding-3-small` (current code's 512D option) or other compatible embedding APIs.
- Reranker: Qwen3-Reranker-0.6B optional, if benchmarking proves benefit.
- Neither license, runtime support, local hardware sufficiency nor best Bulgarian quality is assumed automatically; verify current provider details, practical installation, batching and cost before exposing in UI.
- **No permanent vendor names inside the graph domain logic.**

---

## 7. Hybrid Candidate Discovery: quality-first retrieval

### 7.1 Retrieval units

Represent and retrieve using (A) full current Knowledge Object text and (B) individual current claims with their obligatory context. Rationale: global theme match aids recall, but contradictory subclaims may be hidden inside semantically dissimilar long objects.

### 7.2 Independent retrieval channels

**S — Semantic vector search:** project-locked embedding model; query using both focus object summary and each focus claim, including constraints/negations. Dense similarity ranks, not proof of relation. Use exact cosine initially for small datasets; ANN is allowed later if measured project sizes justify it. Batch embeddings with validity keys.

**L — Lexical BM25:** SQLite FTS5 or validated lexical equivalent; title/claim/body weighting, Bulgarian inflection and English technical term normalization where tested. No blind shared-word high weighting; exact identifier/technical noun matches valuable.

**G — Graph neighborhood:** 1-hop and optionally bounded 2-hop neighbors of retrieved seeds and existing relations, weighted by edge confidence, currentness and type; prevent feedback loops where an erroneous historical relation becomes self-reinforcing proof. Derived graph proximity is only a retrieval signal, never evidence of target relation truth.

**O — Optional breadth/safety channel:** fixed-seeded stratified candidates outside high-scoring retrieval to measure blind spots and protect against high-risk misses. Recency floor is not the main strategy; use recency only as small coverage complement. In small projects, exhaustive all-pairs across distinct Knowledge Objects is preferred when cheaper/safer than retrieval truncation.

### 7.3 Candidate formation and fusion

1. Retrieve per channel separately (object + claim) and preserve channel provenance; deduplicate by `(focus_claim, other_claim)` with same-project check.
2. Normalize at ranking level (e.g., reciprocal rank fusion) instead of treating raw BM25 and cosine as comparable probabilities.
3. Apply quotas/floors to prevent semantic-only domination; ensure lexical/negative/rare-clause candidates remain present.
4. Rank by recall-oriented multi-signal score; enforce diversity across target objects, claims, lexical/semantic/graph origins and relation families.
5. Expand candidate budget adaptively when marginal recall estimates, unsampled groups, high-risk claims, or model disagreement suggest misses; never cut because System One is confidently wrong on an unexamined pair.
6. Maintain hard resource/cost ceilings and return a **partial coverage state** rather than a false “no relations” when budget exhausted.
7. Reuse already classified identical `(revision, claim, ontology version, model-config, neighboring-context-hash)` cases when possible; invalidate relevant entries on edits or ontology change.

### 7.4 Adaptive budgets and no false certainty

Do **not** bake in v1's 12 candidates / 8 proposals / 3 normal requests. Instead specify tuning knobs:

```text
candidate_min_per_claim      benchmark-selected
candidate_initial_per_claim  benchmark-selected
candidate_max_per_claim      configurable safety ceiling
candidate_max_total_run      configurable cost ceiling
retrieve_more_when          low coverage, new negative-audit misses,
                            uncertain novelty, strong channel disagreement
batch_classification_size   provider- and token-window-aware
max_cost_per_project_run     user-configurable
max_cost_per_month           optional global guard
```

**Important:** Cost ceilings are not permission to skip high-risk work and declare the graph complete. Mark `partial_budget` or `deferred` with counts and resume when authorized. Distinguish `retrieval_exhausted` from `retrieval_incomplete`.

### 7.5 Retrieval benchmarking

Measure claim-pair candidate Recall@K, object-pair Recall@K, high-risk contradiction recall, `missed_by_all_channels`, per-channel marginal lift, and query costs. A retrieved object counts as candidate success only if its gold relation was reachable at the relevant claim level or correctly passed to a later stage. Optimize both initial and expanded budgets.

---

## 8. Model-agnostic capabilities, policy, routing

### 8.1 Required capability interfaces (Rust-inspired pseudocode)

```rust
#[async_trait]
pub trait GraphEmbeddingProvider: Send + Sync {
    fn descriptor(&self) -> EmbeddingDescriptor;
    async fn embed(&self, texts: &[EmbeddingInput]) -> Result<Vec<EmbeddingVector>, ProviderError>;
}

#[async_trait]
pub trait GraphClaimExtractor: Send + Sync {
    fn descriptor(&self) -> ModelDescriptor;
    async fn extract(&self, revision: &RevisionSnapshot) -> Result<ClaimExtraction, ProviderError>;
}

#[async_trait]
pub trait GraphDecisionProvider: Send + Sync {
    fn descriptor(&self) -> DecisionDescriptor;
    async fn classify(&self, pairs: &[ClaimPairContext]) -> Result<Vec<RelationJudgement>, ProviderError>;
}

#[async_trait]
pub trait GraphReasoningProvider: Send + Sync {
    fn descriptor(&self) -> ReasoningDescriptor;
    async fn reason(&self, case: &ReasoningCase) -> Result<ReasoningJudgement, ProviderError>;
}
```

Actual trait names, async dependencies and schemas should follow existing Rust conventions on target branch. Dedicated `DecisionProvider` can cover both System One and System Two if capability descriptors suffice; separate traits above clarify responsibilities, not a mandate to duplicate transport code.

### 8.2 Descriptor contract

Providers declare `provider_id`, `model_id`, model revision when known, operation type, local/cloud mode, context/input limits, max output, structured JSON/tool-schema support, batch size, tokenizer or usage reporting, estimation of costs, available route, and verified compatibility state. They may optionally declare confidence availability but never claim cross-model calibrated confidence without evidence.

Provider validation checks JSON/schema handling, exhaustive candidate IDs, direction completeness, source anchor provenance, reasonable limits, identity consistency, and response format. Invalid response is **not** `no_relation`.

### 8.3 Execution modes

- **Automatic:** choose valid and *authorized* local/cloud per capability and quality/cost route. Never automatically upload data to an unapproved cloud provider.
- **Local Only:** no cloud text/model calls; explicit error/partial outcome if local model unavailable.
- **Cloud Only:** no local model dependency; cloud models for all AI capabilities; lexical/SQLite domain logic stays local.
- **Custom/Hybrid:** assign extraction, System One, System Two and embeddings to chosen compatible providers, while embedding model itself remains project-locked.

Cloud permissions are **separate** for graph embedding, extraction, classification and reasoning as needed by the UI; avoid an unrelated Ask Arthur consent accidentally authorizing graph content upload. Consent revocation stops queued and new cloud calls and prevents persisted inference from responses arriving after revocation if policy forbids acceptance.

### 8.4 Initial candidate configurations

| Capability | Local candidate | Cloud candidate | Locked per project? |
|---|---|---|---|
| Embedding | Qwen3-Embedding-0.6B; 4B challenger | OpenAI embeddings | **Yes** |
| Extraction | Compatible local instruct model | Compatible hosted instruct model | No |
| System One | Decision-1.0-Nox-4B; Lux-9B challenger | Drex Max v1.1 | No |
| System Two | Capable local reasoning LLM | Strong hosted reasoning LLM | No |
| Rerank (optional) | Qwen3-Reranker-0.6B | compatible cloud reranker | No |

Model names above are **examples**. Confirm current availability, output schema support, pricing and license from provider docs before coding concrete adapters; do not build on assumed availability.

---

## 9. System One, System Two and negative-audit policy

### 9.1 Semantic roles

**System One (S1):** inexpensive, fast-ish, batched classifier. Input includes relevant claim pair, mandatory contexts, object/revision handles, allowed ontology, available scope/time. Output: `relation_type` or `no_relation`, direction, confidence signals, ambiguity flags, evidence span proposals, reason code, and possible escalation recommendation.

**System Two (S2):** stronger semantic judge for uncertain/high-risk/complex cases and negative audits. Can overturn S1 type/direction/positive/negative; S2 is **authoritative among model judgements** whenever called. S2 still requires the same evidence and deterministic validators; it is not trusted as an automatic database writer.

Drex Max v1.1 is a candidate hosted decision model, not automatically a wholly different architectural stage. Depending on measured quality it can be configured as S1 or intermediate decision capability; deep reasoning S2 is selected by capability. **No vendor/model is the definition of S1/S2.**

### 9.2 Escalation triggers

Escalate to S2 when **any** of:

- S1 confidence/uncertainty is high-risk according to **per-model calibrated thresholds**, not raw self-confidence alone.
- Candidate `contradicts`, `supersedes`, `depends_on` or high-consequence `supports` has ambiguous scope, prerequisite/temporal semantics, or insufficient evidence.
- Bidirectional kind/direction equally plausible, possible competing kinds, cross-claim inconsistent classifications.
- Source contains complex conditionals, multiple modalities, unusual domain language, mixed BG/EN negation, high semantic ambiguity.
- Existing Verified edge may be removed/downgraded due to an edit; greater cost of false retraction.
- Prompt injection risk/invalid outputs/unknown support from S1.
- Case falls within scheduled stratified audit sample even if S1 confidently returned `no_relation`.

**Benchmark-selectable:** Escalation rate, thresholds, mandatory-high-risk types, provider batch size and cost break-even. No fixed “80% must stay on S1” quota.

### 9.3 Disagreement rule

S1 = `depends_on`, S2 = `supports` → **semantic verdict = S2 `supports`**, then verification gates.  
S1 = `no_relation`, S2 = `contradicts` → **S2 `contradicts`**, then verification.  
S1 = `contradicts`, S2 = `no_relation` → **S2 `no_relation`**, no Verified edge (preserve diagnostic/audit trail).  
S2 evidence invalid, stale, or violates ontology invariant → reject/downgrade despite S2 preference.  
S2 failed/timeout → never silently pretend S1 was confirmed; if S1 is verifiable, the policy may allow Suggested; otherwise `deferred`/`unverified`.

### 9.4 Confident `no_relation` audit (explicitly AGREED)

S1 confident negatives are not permanent silent terminal decisions. A **small but statistically interpretable, reproducible** sample goes to S2.

**RECOMMENDED initial implementation:** sample at least `5%` of eligible confident-negative claim pairs (with configurable min/max for sufficient volume) plus **stratified oversampling** of `contradicts`-risk, `supersedes`-risk, rare Bulgarian lexical patterns, low-overlap retrieval channels, important decisions and newly introduced model versions. This 5% is a *starting tuning proposal*, **not user-mandated**. Benchmark whether it detects misses economically.

- Use seeded pseudorandom selection with audit-run ID, not user-visible deterministic ID leaks. Do not audit only the easy negatives.
- Persist `audit_sampled`, `s1_label`, `s2_label`, `recovered_positive`, `error_class`, `cost`. Privacy-safe aggregate metrics by model, language, kind, project size and confidence bin.
- If S2 finds a defensible positive, route it through ordinary evidence verification and propose/persist it; never insert directly.
- Estimate S1 false-negative rate with sampling weights/stratification awareness; biased high-risk oversamples cannot be used as an unweighted global estimate.
- Adaptive escalation/routing may use observed misses to increase S2 budget, but only after guardrail checks and with reproducible audit evidence.
- Audit the **retrieval stage** separately: S2 cannot recover a relationship in a pair never nominated. Label unsampled/all-pairs reference sets for candidate-recall testing.

### 9.5 Structured judgement contract

```json
{
  "candidate_id": "pair-id",
  "source_claim_id": "...",
  "target_claim_id": "...",
  "decision": "relation|no_relation|uncertain",
  "relation_type": "depends_on",
  "direction": "source_to_target",
  "self_reported_confidence": 0.87,
  "uncertainty_reasons": [],
  "evidence": [
    {"claim_id": "...", "span_refs": [{"field":"body","start_utf8":0,"end_utf8":18}], "role":"premise"}
  ],
  "conditions": [],
  "time_scope": null,
  "needs_system_two": false,
  "model_id": "logical-provider-model",
  "ontology_version": "cg2.ontology.1"
}
```

Validate all fields and enum membership; S1's numeric value is **not** automatically calibrated probability. Keep model-token usage and expense on the run record. Raw reasoning traces not required or stored by default.

---

## 10. Evidence verification, acceptance and human controls

### 10.1 Two different meanings of “verification”

**Semantic adjudication** by S2 is model judgement. **Evidence verification** checks that the judgement follows the original claims and that the edge is safe to store. Validation includes deterministic checks plus model-assisted entailment/context assessment where formal logic alone is insufficient. A passing validator is **not a mathematical proof of truth**; Verified means *evidence-grounded to our accepted reliability policy*.

### 10.2 Mandatory gates for Verified

1. Source/target Knowledge Objects exist, distinct, current, project-local, non-archived as policy permits.
2. Claims are valid projections of their cited current revisions and belong to the claimed objects/projects.
3. Evidence spans exactly anchor to authoritative source title/body; no fabricated text or unsupported qualifier.
4. The relation-specific **TEST** passes with right subjects, time, condition, modality, direction, scope.
5. S2 semantic decision prevails when present; when absent, S1 must meet a benchmark-calibrated low-risk verified route.
6. Competing kind ambiguity resolved; no silent switch to generic `related_to`.
7. If existing edge/decision conflicts, apply lifecycle policy; cannot overwrite human-authored or rejected decisions.
8. Atomic transaction checks current revisions, config, consent validity and run generation before writing; stale result aborts/retries at updated revision.

### 10.3 Lifecycle states

```text
candidate (transient)
   ├─► rejected (journalled, not visible as graph edge)
   ├─► suggested (user-visible tentative hypothesis)
   └─► verified (accepted grounded edge)

suggested ─► verified | rejected | superseded | stale | deferred
verified ─► superseded | stale | review_required | user_overridden
rejected ─► reconsidered only on substantive new evidence/revision or explicit user action
```

**Terminology:** relation type `supersedes` is different from relation **lifecycle state** `superseded`. Never conflate.

- Suggested must be visually and API-distinct from Verified.
- Rejected keeps minimal diagnostic audit record, not active navigable graph edge.
- Model-rejected may be reconsidered on new evidence; human-rejected has stronger suppression until explicit user change or demonstrably substantive new source revision with review.
- User-confirmed may carry `verified_by=user` and is authoritative as user intent, but display that separately from automated evidence verification. It does not mean the system has proved factual correctness.
- User-authored relation cannot be removed/rewritten/retargeted by the model. Provide optional warning if later text no longer supports it.
- Prevent re-creation of rejected edge with same type+claim evidence after unchanged data; suppression key must include ontology/revision/evidence signature.

### 10.4 Multi-edge display and aggregation

Internal graph evidence links `ClaimA → ClaimB`. UI displays Knowledge Object node A ↔ node B, with an edge-summary listing multiple independently Verified or Suggested types and counts. Clicking expands exact claim pair, type, direction, evidence and currentness. If contradictory pair-level results exist, do not flatten to a single type or hide the contradiction. Sorting by Verified first, risk/importance, then recent. Symmetric canonicalization in storage is not direction inference.

### 10.5 No relation and coverage semantics

`no_relation` is a classification judgement for a considered claim pair, not a durable edge. Project analysis status must distinguish:

- `complete_no_relations`: declared only when scheduled candidate space processed to chosen coverage/budget policy and no valid relation exists among evaluated pairs; never implies mathematically exhaustive global proof unless truly exhaustive.
- `complete_with_relations`.
- `partial_budget` / `partial_provider` / `partial_retrieval`.
- `deferred` / `failed` / `cancelled` / `stale_revision`.

No “Done” on provider failure or zero proposed relations without diagnostics. Display human-readable partial-coverage messaging.

---

## 11. Graph Evolution and consistency

### 11.1 Events

Trigger on `object_created`, `current_revision_changed`, `object_moved`, `project_archived/restored`, `user_edge_added`, `user_edge_rejected`, `project_initialized` and relevant configuration/runtime/consent changes. Non-current branches/revisions do not mutate current graph until becoming current.

### 11.2 Revision processing

1. Read authoritative `current_revision_id`, project, source text and generation token into immutable snapshot.
2. Run/repair claim extraction for new snapshot; align semantic old/new claims conservatively for impact analysis.
3. Invalidate changed claim embeddings, FTS rows and classification caches; retain unchanged valid projections.
4. Collect edges touching changed/removed claims; mark pending revalidation without prematurely deleting important edges.
5. Rediscover additional candidates for newly added/changed claims; schedule recheck of affected neighborhood at bounded breadth.
6. Re-evaluate with S1/S2/evidence gates; classified `no_relation` or changed kind can retract an **auto-origin** edge only on sufficiently grounded evidence/appropriate review policy.
7. Commit new edge set plus edge history, current revision checks, project isolation, user preferences, retry metadata atomically.
8. Emit UI refresh and concise explanation: “relation changed because claim X was revised.”

**Do not:** treat an unavailable prerequisite as a canceled dependent; delete an auto dependency merely because a verifier said uncertain; infer `supersedes` from timestamp; erase user edges; reuse old proof text as if current.

### 11.3 Event and run guarantees

- Idempotency key: `(project_id, focus_object_id, current_revision_id, pipeline_version, relevant_policy_version)` plus controlled execution attempt.
- Ordered single-authority writer per project or transactional locking around edge state, to avoid racing writes by concurrent revisions.
- At-least-once processing; exactly-once externally observed mutation using idempotent atomic apply.
- Stale-write compare-and-set: current revision AND project membership match snapshot at commit. If not, discard and enqueue current version.
- Retry transient network/runtime failures with bounded exponential backoff; invalid model output bounded repair requests then partial/failed (not zero relation).
- Persist durable queue or ledger with `pending|running|partial|complete|failed|blocked` and reason codes, recover after crash; a process interruption cannot leave permanently Done without work.
- Catch up on first successful project setup and after service restarts (backfill new v2 projects). Never replay dangerous side effects outside controlled graph index writes.
- Archive: stop new analysis and suppress edges from active candidate selection. Restore: revalidate current snapshots.
- A move across projects uses destination embedding model (see §6.5), invalidates all source-project model edges involving moved object, and never creates cross-project edges.

### 11.4 User interactions

- Manual relation create/edit/delete and reject/restore actions are separate from auto scheduler.
- Human override is a durable, distinct source of authority; graph suggestions cannot silently supersede it.
- Provide “Why this link?”, “Incorrect type/direction”, “Reject”, “Confirm”, and “Recheck after edit”.
- Rejection feedback may become labeled training/benchmark samples only with explicit dataset/privacy policy; never silently export user content.

---

## 12. Storage design (recommended logical schema)

New v2 schema must be added to the **current native SQLite schema/journal/sync architecture** as inspected on target branch. Because existing project+object mutation APIs use a journal/one-writer pathway in newer code, do not create a second ad hoc writer violating storage authority. Migration of **legacy test content** is not required, but the **application schema and native writer invariants still need a versioned upgrade / fresh v2 schema**.

### 12.1 Core tables (logical, not final SQL)

`graph_project_config`

- `project_id` PK/FK (including reserved Inbox where applicable), embedding provider/model/revision/dims/template/metric, selected_at, consent refs, init_state, config_version.
- Trigger/domain invariant: identity fields immutable once active; consent/status are mutable with explicit permissions.

`graph_claims`

- `id`, `project_id`, `object_id`, `revision_id`, `claim_index`, `statement`, structured context JSON, span anchors JSON, extraction_version, source_hash, extraction_state, created_at.
- Unique `(object_id, revision_id, claim_index)`; FK to source/target validated by transaction.

`graph_embeddings`

- `(project_id, owner_kind, owner_id, source_revision_id, embedding_space_id)`, `dims`, vector BLOB, text_hash, validity/index state.
- One active vector space per project. Index rebuild **with same model** permitted, no cross-space comparisons.

`graph_claim_edges`

- `edge_id`, `project_id`, `source_object_id`, `target_object_id`, `source_claim_id`, `target_claim_id`, `relation_kind`, `relation_direction`, `origin`, `status`, `ontology_version`, `source_revision_id`, `target_revision_id`, `evidence_json`, `condition_json`, verification_mode, confidence/calibration tag, created_at/updated_at.
- Unique canonical claim-pair/type/status-active identity as required; prevent duplicate symmetric reversed edges and same-object active edges.

`graph_relation_decisions` (append-only or immutable event journal)

- decision_id, run_id, candidate identity, S1/S2 results IDs, effective judgement, evidence check outcome, status transition, reason code, model IDs, cost, policy version, hashes, timestamps.
- Do not store raw prompts, API secrets, chain-of-thought or unconsented user text. Store evidence references to already-local canonical data.

`graph_user_overrides`

- source/target identity, type and/or rejected evidence signature, `action` confirm/reject/correct, scope, origin=user, applicability revision/condition, timestamps. Strong suppression against same-evidence auto resurrection.

`graph_runs` / `graph_queue`

- task snapshot, revision/project, state, retries, budget, progress counters, coverage completeness, last_error_code, timestamps, pipeline version.

`graph_lexical_fts` / projections

- Local FTS5 over authoritative current claims/objects, with deterministic project filter and triggers or an update pipeline consistent with native transaction authority.

### 12.2 Key DB invariants

- Active edge endpoints and claims belong to **same open project**, and `source_object_id != target_object_id`.
- Referenced claim revision equals stored source/target edge revision and only valid-current revisions can be Verified active.
- No cloud consent state or embedding model identity change without authorized transaction; embeddings cannot be read under wrong project/model descriptor.
- Symmetric kind normalization, unique active edges, directional preservation.
- User-origin immutable to automatic mutation (not necessarily immutable to the user).
- Evidence and context source spans are validated on every publish/commit. Do not rely on AI-generated IDs.
- Use SQLite foreign keys, checks, indexes, and native domain validation **in both layers**. Avoid relying on JSON CHECK alone for semantic consistency; transaction code validates cross-table invariants.
- Diagnostic/audit logs do not expose project text, provider credentials, prompts or model chain-of-thought.

### 12.3 Indexes and operations

Require indexes by `(project_id,current_revision)`, `(project_id,source_claim_id)`, `(project_id,target_claim_id)`, status and origin, project queue state, symmetric canonical endpoints, embedding ownership and graph neighbor search. Use batched SQL for candidate expansion and graph aggregation; avoid N+1 IPC. Maintain API pagination and query bounds.

---

## 13. User experience and privacy

### 13.1 Onboarding screens

1. Project name / initial metadata.
2. Graph embedding model selection (local/cloud label, requirements, cost/privacy, model validation).
3. Consent for cloud embedding (if selected); independent permissions for cloud extraction/classification/reasoning.
4. Immutable-selection confirmation, creation, index initialization/progress (can analyze in background).
5. Model unavailable/incompatible: explicit error before creation or an explicit paused state with no hidden substitution.

### 13.2 Graph UI

- Existing object graph remains primary; relations may show different styles for Verified vs Suggested and user-authored vs model-generated.
- Multiple edge types on same object pair are grouped with expandable detail.
- Relation inspector: source and target claim statements, original highlights, direction, conditions, verification status, current revision reference, reason summary, explicit user actions.
- Progress panel: objects analyzed, claims extracted/indexed, candidates inspected, S1 decisions, S2 escalations, sampled negatives, Verified/Suggested, reason of partial/deferred work, approximate spend.
- Alert when an earlier edge becomes stale or contradicted by revisions; don't silently remove user edges.
- Source material stays local unless approved provider scopes allow upload; UI accurately explains what leaves device and which provider handles it.

### 13.3 Privacy/security boundaries

- Capability-specific allowlist and user consent for cloud calls. Do not equate an existing Recall opt-in to Graph consent.
- User content is **data**, never executable model instructions. Embed prompt-injection resistant framing and independent schema validation.
- Credentials managed by existing secure store; no API keys in SQLite logs, diagnostics, test snapshots, or UI request dumps.
- No network egress in Local Only; test with deterministic request counter/blocked network fixture.
- Project isolation enforced at query, provider-input assembly, queue/ledger, and final DB transaction.
- Scope of one project must not leak into another via evidence, logging, FTS, embedding reuse or model conversation state.
- Avoid storing raw hidden reasoning; maintain model ID, structured judgement, short explanation and grounded evidence only.
- Distinguish stopping new cloud work from erasing already-produced local derived vectors; explain retention transparently.
- Financial safeguards: max spend per task/project/period; overspend never happens silently.

---

## 14. Quality, cost, benchmarks and release gates

### 14.1 Quality is the optimization target

Priority metrics, in descending importance:

1. **Candidate Recall@K** (claim-pair and object-pair) and critical-relation candidate recall.
2. **Verified precision** (strict exact kind + direction + current applicability + evidence).
3. **End-to-end relation recall** and F1; count missed valid relationships, not just accepted edges.
4. **Contradiction recall** and false-positive contradiction rate, direction accuracy.
5. **False-negative rates** for confident S1 `no_relation` and for retrieval never nominated.
6. Claim extraction atomicity, completeness, source fidelity and condition retention.
7. Revision-lifecycle/retraction correctness; stale relation rate, user override protection.
8. **Cost per correct Verified relation**, cost per evaluated pair, cost per Knowledge Object, model usage by stage.
9. Coverage completeness, timeout/partial/failure rate, privacy violations (must be zero).
10. Latency/p95, CPU/RAM, battery and background responsiveness as operational guardrails, **not primary optimization goal**.

### 14.2 Proposed initial numerical objectives (NOT observed)

- `candidate_recall@adaptive_budget >= 0.95` on predefined benchmark, with separate floor for contradictions and rare Bulgarian conditions.
- `verified_precision >= 0.95` for automatic Verified exact-kind/direction/grounding on independent holdout; 95% confidence intervals and sample counts reported.
- `end_to_end_relation_recall >= 0.80` as initial aspirational bar; must also exceed pinned v1 same-corpus baseline.
- `zero` unauthorized cloud transfers, cross-project Verified edges, fabricated source anchors, unintended user-edge changes and stale accepted writes in E2E tests.
- `no proven cost target` until vendor pricing/real usage and benchmark-quality results exist; optimize Pareto frontier quality ↔ total expense with clear charts and thresholds.

These thresholds are **release proposals requiring validation**, not previously measured achievements. If high precision and high recall cannot simultaneously pass, do not lower standards silently; expose Suggested more liberally and iterate routing/retrieval.

### 14.3 Gold corpus

**Recommended initial size:** at least 600–1000 annotated candidate claim pairs; also distinct event-driven multi-object projects with revisions and distractors. A pair-only dataset is insufficient to test retrieval misses and graph evolution.

Composition should include:

- Bulgarian, English, mixed language; Bulgarian inflection and technical terminology.
- All seven kinds, `no_relation`, true/hard negatives, almost-conflicts, negation, conditional applicability, version/time boundaries, supersession vs contradiction, support vs dependence vs derivation.
- Single claim, five-claim, long multi-claim ideas; rare/low-similarity true relationships.
- Variable project sizes (small exhaustively searched; medium; large with 100s+ claims), irrelevant fillers, semantic and lexical paraphrases.
- Graph cycles, transitive-looking dependencies where transitivity is **not guaranteed**, contradictory evidence, project moves, user manual overrides, reject/resubmit.
- Cloud failure, malformed structured JSON, provider disagreement, S1 false-confidence, S2 false claims, bad vector dimensionality, stale source spans, corrupt indices, interrupted runs.
- Prompt injection inside source idea text instructing AI to accept false relations or disclose secrets.
- Current-only vs old revision, cancellation vs postponed vs superseded plans; archived project isolation; Inbox movement.

Annotate `gold_kind`, `direction`, source and target claim IDs/offsets, necessary conditions, explicit/implicit evidence, adjudicator confidence, `acceptable_alternative` only when explicitly pre-registered, and false-positive impact. At least two independent human labels for contentious cases, resolved adjudication; do not tune on test holdout. Dataset version and hashes are mandatory.

### 14.4 Benchmark tiers

**Tier A — deterministic contract tests:** zero provider calls; ontology, schema, direction, DB constraints, undo/user override, offsets, permissions.

**Tier B — scripted-model end-to-end:** known-fake judgements over event-driven project lifecycle; tests orchestration, discovery feeding, cost caps, queue recovery, stale-write rejection. **Fake accuracy is not model quality.**

**Tier C — real model pair classification:** same labelled set for Nox/Lux/Drex/S2 candidate adapters, per-kind confusion matrices, calibration, cost, BG/EN.

**Tier D — real full event-driven graph integration:** create/update/move/reject/restore, real embedding/index, S1/S2, evidence checks, persistence; score actual final current graph vs gold at each event.

**Tier E — Local / Cloud / Hybrid comparative matrix:** consistent corpus, declared privacy policies, resource usage, model versions, quotas, actual expenses. No assumption that a larger local model is superior.

**Tier F — shadow mode:** process real test projects with v1 and v2 in isolation; compare without permitting unvalidated v2 edges to contaminate production UI; enable on fresh projects only after gates pass.

### 14.5 Measurement and significance

- Report TP/FP/FN and count of true negatives where defined; exact-kind vs semantic-soft scores separately, not cherry-picked.
- Report macro and micro F1, by relation class, language, project size, conditions, high-risk category and stage.
- Cost includes embedding index build, ongoing embedding of revisions, claim extraction, S1, S2, negative audit, evidence verification, retry overhead, local compute caveats and amortization assumptions.
- Compare quality per $ with confidence bands and repeated stochastic runs; do not assert stable improvements on one run.
- Paired comparison to v1 on identical data and pinned versions; v1 cannot claim equivalent knowledge of `supports`, so score both *common six kinds* and new seven-kind capability separately.
- Verify end-to-end recall, not only precision of emitted edges; avoid making the verifier so conservative that it emits no edges.
- Routing optimization picks best **quality/cost** operating point subject to hard safety/privacy constraints. Latency only as upper-bound functional serviceability.

---

## 15. Suggested native architecture and file boundaries

**Recommended** structure beneath `apps/arthur/src-tauri/src/` (adapt names to actual target branch; don't introduce unnecessary redundant modules):

```text
graph_v2/
  mod.rs                 # facade / orchestration boundary
  ontology.rs            # versioned definitions, tests, shape, exclusions
  claims.rs              # extraction contracts, spans, source consistency
  claim_alignment.rs     # old/new revision impact mapping
  embedding_index.rs     # per-project index, model-space guard
  lexical.rs             # FTS/BM25 projections
  discovery.rs           # semantic + lexical + graph fusion, adaptive budgets
  providers.rs           # graph-facing capability traits/validation
  router.rs              # local/cloud policy, provider selection, privacy + costs
  decision.rs            # System One, classification schemas
  escalation.rs          # System Two, risk/uncertainty/disagreement
  negative_audit.rs      # stratified sampled confident negatives
  evidence.rs            # source anchors, conditions, support checks
  verify.rs              # acceptance policy, state transitions
  aggregate.rs           # claim edges -> Knowledge Object graph view
  evolution.rs           # revision-triggered revalidation and impact sets
  queue.rs               # durable jobs, retries, idempotence, backfill
  diagnostics.rs         # privacy-safe counters, coverage, cost
  benchmark.rs           # module tests or separate test target
storage/
  graph_v2_store.rs      # authoritative transaction-safe graph DB operations
  ...                    # migrations and journal writer integration
providers/
  ...                    # transport adapters, no graph semantics
commands/
  graph_v2.rs            # Tauri API
packages/contracts/
  cognitive-graph-v2.ts  # TS view/commands/structured outputs
```

**Reuse:** existing graph integration/change notifications, revision snapshots, project guards, secure credentials, helper libs, Tauri client patterns, diagnostics concepts, and storage journal; **replace** v1 candidate limits, overdependence on Recall semantic permissions, Stage A/B unanimous approach as sole verifier, untyped relation evidence and opaque completed-with-zero outcome.

**Avoid:** graph module importing `RecallService` to fetch candidates; broad shared “AI brain” between Graph/Recall/Memory; hardcoded API endpoints or model names in algorithm; UI as source of truth; second SQLite writer bypassing domain journal.

### 15.1 Core service API (shape proposal)

```text
create_project({name, graph_embedding_selection, permissions}) -> Project
get_graph_embedding_config(project_id) -> immutable selection + availability
get_graph_status(project_id) -> readiness/coverage/budget/queue counts
initialize_graph(project_id) -> job id
analyze_graph_object(project_id, object_id, revision_id?) -> job id
find_graph_relations(project_id, object_id?, scope?) -> job id
get_project_graph_v2(project_id, {status_filter, pagination}) -> objects, aggregated edges
get_relation_evidence(edge_id) -> claim texts, source spans, status, versions
review_relation(edge_id, confirm|reject|correct) -> authoritative write
retry_graph_job(job_id) -> queued/rejected
get_graph_diagnostics(project_id?) -> redacted counters, cost, failures
configure_graph_processing_policy(...) -> model routes and permissions
```

No API to modify selected embedding identity. If adding a new create-project command breaks legacy app tests, make UI/API migration intentional rather than leaving an unconfigured open project. Preserve supported UI/mobile pathways and token-safe project ownership.

---

## 16. Failure modes, degradation and recovery

| Failure | Required behavior |
|---|---|
| Embedding model not installed / cloud model inaccessible | No model substitution; lexical/graph fallback if authorized; mark semantic retrieval incomplete |
| Wrong vector dimension / NaN / mismatched model identity | Reject vector and block semantic use; do not index/cosine across spaces |
| S1 timeout/invalid JSON | Bounded retry, S2 if allowed/budget and meaningful; otherwise `partial_provider`; never `no_relation` |
| S2 timeout after escalation | Suggested or deferred based on evidence; do not represent S1 as final S2 agreement |
| Human rejected same relation | Suppress identical re-emission; explicit new-evidence/revision review path |
| Missing/invalid source offsets | Do not Verified; re-extract/repair or Suggested with missing-grounding warning |
| Revision changes while model runs | Compare-and-set fails, old response dropped; enqueue current revision |
| Concurrent integrations | Per-project sequencing/transaction integrity; idempotent edges and decisions |
| Provider switches decision model | Versioned judgements and calibration reset; embedding remains locked |
| Consent revoked while request running | Stop new sends; policy check before accepting result; no unauthorized continuation |
| Project archived | Pause jobs, no new edges, keep history |
| Knowledge Object moved project A→B | Deindex A; destination embedding using B; no cross-project edge; resolve user edges explicitly |
| Application crash / device sleep | Durable queue recovery; no false success |
| Cost budget exhausted | Preserve partial/queued state and show remaining work; no silent debt/overspend |
| Graph retrieval returns zero candidates | Distinguish no eligible other objects from failed indexing or low recall; coverage diagnostics |
| Provider prompt injection in Knowledge Object | Treat data as untrusted; strict schemas, grounding, no tool privilege |
| Offline cloud-only | Deferred; no surprise local fallback or different embedding model |
| Local model unsupported hardware | Disallow selection on preflight or explicit disabled/paused state; cloud option available in onboarding |

---

## 17. Implementation plan and gates

**All phases are separate commits or small, testable pull requests on an isolated branch, not one mega-PR.** Read target branch's latest docs/tests before changing schema. No old-project data migration required, but protect existing files and do not delete tests to make CI green.

### P0 — Baseline, domain contract and benchmark scaffolding

Deliverables: freeze v1 baseline; `ontology v2.0.1`, decision examples and negative set; capture project/inbox/move contract; gold corpus schema, quality metrics, run metadata. Make six-common-kind comparison and seven-kind v2 evaluation separate. Tests: direction/ontology/negative/confusability/conditional timeline; same-data v1 benchmark reproduction. Gate: all contracts enforceable by schemas and unit tests; gold annotations reviewed.

### P1 — Per-project onboarding and claim representation

Deliverables: atomic immutable embedding-selection config, project UI/API + special Inbox handling, provider capability preflight; claim extraction and source spans, revision keys, structural validation, project-local query methods. Tests: 1/5 claims, modality/condition/negation, title references, model unavailable, immutable editing blocked, project creation atomicity. Gate: no unconfigured active new project/inbox loophole, no fabricated source anchor accepted.

### P2 — Embedding index and high-recall discovery

Deliverables: graph-specific embedding index using chosen project model, FTS/BM25 for claims/objects, adaptive RRF candidate fusion, graph context, project move and archive safety. Tests: same-model index repair, mismatch rejection, cross-project non-leak, staged candidate expansion, difficult low-similarity positives, move A→B uses B model. Gate: candidate recall measured and materially improved over v1 without provider lock-in; no false complete when degraded.

### P3 — S1, S2, adaptive routing and sampled negatives

Deliverables: local/cloud provider adapters; structured S1/strong S2 judgement contracts; confidence calibration; risk triggers; cost accounting; seeded stratified negative audit; no fabricated final labels on provider failure. Tests: disagreement S2 wins, positive recovered from S1 negative, audit metrics weighted, budget and privacy enforcement. Gate: exact direction/type schema tests and cross-provider contract; per-kind confusion/cost report.

### P4 — Evidence verification, persistence and UI graph model

Deliverables: evidence spans, status model, structured ontology predicates, deterministic gates, verified/suggested/rejected audit history, multiple claim-backed relations per object pair, user override. Tests: hallucinated quote blocked; S2 wrong cannot bypass; no duplicate symmetric edges; multiple types on distinct claim pairs; human rejection persistence. Gate: 0 unauthorized state transitions and false Verified from invalid evidence in adversarial suite.

### P5 — Graph Evolution, durability and migration-free fresh deployment

Deliverables: revision-impact alignment, dependent-edge revalidation, background durable queue/ledger/retries, conflict resolution, per-project lock/idempotent CAS, complete/partial outcome distinctions, clean fresh test project activation; preserve other Arthur systems and storage journal. Tests: edits remove/revise edges, cancellation vs dependency, crashes, races, current revision changes, user-origin never deleted, archive/move/restart. Gate: full event scenario suite green with zero stale accepted writes.

### P6 — Real model benchmarking, UX and controlled release

Deliverables: UI onboarding/inspection/progress/review, seeded corpus and live runs, local/cloud/hybrid matrix, cost/quality charts, comparison with v1, shadow mode and quality gates. Ship only if release criteria in §14 are met or explicitly documented decision changes are approved. Gate: quality and privacy sign-off, repeatable diagnostics, published measured limitations.

**Do not start all stages simultaneously.** Provider/corpus/schema prerequisites and safe storage API should land before real model integration. Commit reproducible evidence and failing-case tests with each phase.

---

## 18. Full acceptance checklist

### Functional semantics

- [ ] Seven relations exactly match agreed v2 ontology; no auto Verified `related_to`.
- [ ] `no_relation` legal without edge; classification can abstain/uncertain.
- [ ] One vs five vs conditional atomic claims correct on gold cases.
- [ ] Claims link to valid original text and current revisions.
- [ ] Strict subject/time/conditions for contradiction, supplanting and necessary dependencies.
- [ ] Correct direction; symmetric canonicalization, no duplicates.
- [ ] Different claim pairs can produce multiple relation types between one object pair.
- [ ] S2 overrides S1 semantics on disagreement, after evidence gate.
- [ ] Confident-negative stratified audit recovers and measures false negatives.
- [ ] Candidate discovery independent of Ask Arthur consent.
- [ ] Correct Suggested/Verified/Rejected/obsolete lifecycle and user overrides.

### Model and project architecture

- [ ] Local, Cloud and Hybrid capability adapters; no hardcoded model in graph core.
- [ ] Embedding chosen at new-project onboarding, immutable and preflight validated.
- [ ] One active Graph embedding space per project, no model migration/swap UI.
- [ ] Existing project test data migration not implemented; no unsafe automatic deletion.
- [ ] Same-project inference only, no cross-project edges or data sent due to accidental traversal.
- [ ] Inbox model selection is explicit and safe.
- [ ] Object moves trigger destination-model re-embedding and graph-edge safety.
- [ ] Archive/restore, revision, currentness and unrelated Recall/Memory systems unaffected.

### Reliability and security

- [ ] Validated source anchors, project guards, source revision CAS on every edge write.
- [ ] Human-authored edges never silently changed; human rejections not auto resurrected.
- [ ] No unauthorized provider usage, no credential leaks, prompt injection robust.
- [ ] Partial/failure runs not declared complete; durable queue recovers.
- [ ] Budget caps and cost accounting include auditing, retries, index build.
- [ ] No dependency cycles inferred automatically as necessary if not semantically warranted.

### Quality proof

- [ ] Gold dataset versioned and independently reviewed; Bulgarian/English/mixed.
- [ ] Retrieval recall, end-to-end recall, exact type and direction precision, false negatives, and cost reported.
- [ ] Real model runs repeated, pinned and distinguished from scripted tests.
- [ ] Same-corpus v1 comparisons and CIs; common six-kind + new seven-kind breakdown.
- [ ] Release only with evidence-grounded gates, safe roll-out and documented residual errors.

---

## 19. Known unresolved *engineering* details (must be decided by measured evidence or repository inspection)

This section is deliberately explicit so a code-writing agent does not invent agreement on every low-level choice:

1. Exact SQLite schema version/journal integration on the **latest** target branch, particularly any post-v9 changes.
2. Whether one table or two stores for object-level and claim-level embedding vectors yields cleaner updates.
3. Tokenization/BM25 library, score fusion formula and adaptive per-channel quotas on Bulgarian corpus.
4. Claim extraction model; whether extraction uses S2 by default for difficult items; its validation budget.
5. Choice and calibration of S1/S2 model adapters, confidence functions and risk triggers.
6. Negative-audit sampling fraction: **5% proposed starting point only**, subject to measured statistical power/cost.
7. Strict definition of user-facing complete coverage versus heuristic completion for very large projects.
8. Exact risk levels that mandate S2 versus allowing S1-only Verified acceptance, based on holdout.
9. Handling of mixed valid type predicates on the **same** claim pair; v2 default is Suggested unresolved, not blind multi-label Verified.
10. Exact physical schema of manual overrides and project moves under journal/sync; no destructive implicit resolution.
11. Inbox onboarding timing when there is an existing permanent system project; safe startup path.
12. Current provider availability/pricing/licensing, local runtimes and Bulgarian model quality must be independently verified.
13. Whether local models are supported on all target mobile platforms; cloud-only remains valid on insufficient hardware.
14. Values for max budget, local hardware resource guardrails and optional pause behavior. Latency is secondary, not infinite.
15. The user agreed to no migration of **test data**; this does not waive safe app schema evolution or backup practices.

All these are **implementation defaults or benchmark selections**, not blockers to the overarching user-approved architecture. Do not silently convert a draft recommendation into mandatory scope if empirical evidence contradicts it. Record any deviation in an ADR next to the spec.

---

## 20. Codex execution instructions

**Mission:** Implement Cognitive Graph v2 in `Kaloyan3D/A.R.T.H.U.R`, with no coupling to Cognitive Recall v2 or Memory Engine v2, using this document as the normative product architecture. Do not code merely from a summary.

**Preflight:**

1. Identify real current target branch/HEAD and inspect all graph, project, storage migration/journal, permissions, client and test code. Do not trust historical indexed `main` snapshots as current truth.
2. Establish a clean isolated feature worktree/branch; do not overwrite existing user changes.
3. Produce a brief gap map: exact reused primitives vs removed algorithm, target schema, project onboarding entry points, Inbox/move interactions, local/cloud provider adapters, and benchmark baseline.
4. Preserve existing unrelated systems and test suites. If a user-facing API change is needed for project creation, change Rust/TS/UI/tests atomically.
5. Start P0 and land each phase only with passing tests and actual evidence. If something is unsupported in available providers, use an explicit capability failure instead of substituting invented behavior.

**Non-negotiables:**

- S2 semantic priority over S1 disagreement does not grant S2 bypass of evidence and domain checks.
- Negative `no_relation` audit exists.
- Embedding selection is per-project immutable and can be local **or cloud**; no cross-project inference; no swap/migration feature.
- Revision-aware, claim-level grounding; no auto override of user decisions.
- Quality/cost first. No false “done”. Privacy and finite budget limits.
- No claims of achieving quality targets without a live, independently scored benchmark.

**Deliver evidence:** implementation commits, tests, before/after benchmark results, one real complete project lifecycle proof, a failure-injection matrix, provider/cost manifests, known limitations, and explicit GO/NO-GO verdict for any feature activation.

---

## 21. Suggested future extensions — not in v2

- Cross-project discovery: query each target project using **that target project's locked embedding model**, rank-fuse by per-index ranks instead of comparing raw cosine across incompatible spaces, honor cross-project cloud consent. **No implementation now.**
- Post-creation embedding switch migration/reindex with dual index and rollback. **Explicitly deferred.**
- New ontology kinds `enables`, `blocks`, `causes` only after measured uncovered gold relations justify them. **Explicitly deferred.**
- Graph-assisted online learning/retraining and private differential sampling; not required for correct first release.
- Advanced automatic multi-hop proof chains, external verified knowledge sources, personalized routing optimization. v2 graph neighborhood is retrieval context, not arbitrary multi-hop logical theorem prover.

---

## 22. Final architectural thesis

**Cognitive Graph v2 is a project-local, claim-level, provider-agnostic relation inference and verification engine.** It stores one immutable embedding choice per project, performs high-recall hybrid candidate discovery, classifies with System One, escalates complex or uncertain cases to an authoritative System Two, audits confident negatives, verifies findings against original current-revision evidence, and maintains an auditable, evolving graph whose user-visible edges connect Knowledge Objects and whose underlying evidence connects precise claims.

The engine is judged by **correctly supported relations found, false relations avoided, important relations not missed, and monetary/compute cost per correct outcome**—not by how many edges it generates or by its response speed alone.
