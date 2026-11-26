# Arthur Studio Cognitive Graph — independent architecture audit and redesign proposal

24 November 2026 · branch `codex/cg2-confidence-first` · HEAD `12ac71b` · working tree: uncommitted `verification_correctness_tests.rs` exporter and untracked `cleanroom-paused-2026-11-24/` (both left untouched).

Scope: read-only analysis of source, documentation, retained exports and **copies** of the three application-profile SQLite databases. No inference was dispatched. No production code, profile, credential, ledger or historical record was changed. The cancelled clean-room run was not resumed. The only new files are this report, the measured outputs beside it and two offline scripts in `tools/`.

Evidence labels used throughout:

- **[M]** measured from retained records in this audit (reproducible with `tools/`).
- **[R]** taken from a prior report and spot-checked against records.
- **[E]** estimate or projection. Not an experimental result.
- **[L]** literature or model knowledge. Recalled, not re-verified in this session. Check the primary source or model card before acting on it.

---

## A. Executive verdict

**Is CGv2 fundamentally sound?** Its *foundation* is sound. Its *semantic pipeline* is not. Revision-bound sources, exact-span citation validation, permission generations, durable reservations, crash-safe request ledgers and the Connections GUI are good engineering and should be kept. The decision pipeline built on top of them (P1 → claim-pair P2 → Drex → Muse on every candidate → Muse reading → Muse proof → a large deterministic gate) is the wrong shape for the product.

**Is it overengineered?** Yes, in two specific ways. First, it spends its inference in the wrong places. Second, it uses deterministic machinery to compensate for errors that its own decomposition introduced. Policy and accounting complexity is *not* the problem. That complexity guards real invariants.

**The five largest architectural mistakes, each tied to evidence:**

1. **The worker is strictly serial.** Every clean-room and incremental Muse request ran with **at most one request in flight** [M]. The clean-room run spent 59 minutes of wall-clock time on 450 sequential Muse calls plus Drex, embedding and native work. In 927 of those seconds, no Muse request was running at all [M]. This bottleneck, not model speed, is the main cause of the "three-hour" projection. It is an implementation defect with an easy, safe fix.
2. **System Two runs on every candidate, and in the high-confidence region it adds errors without recovering any.** In the original run, Muse S2 flipped five Drex negatives with `p(no_relation) ≥ 0.9` to positives. Source review judged **all five unsupported** (P05, P14, P24, P26, P27). The four flips between 0.8 and 0.9 were ambiguous or had insufficient evidence. **None of the nine flips at or above 0.8 was source-supported** [M]. Across 1,899 Drex negatives at ≥ 0.95 from three runs and two different S2 models, S2 disagreed only 6 times [M]. S2 on these candidates costs ~90% of all LLM calls and contributes false positives.
3. **Same-model verification is correlated confirmation, not verification.** All **six** defensible Grounded relations were Drex-positive *and* Muse-agreed. All **five** incorrect Grounded relations, and both disputed ones, were Drex negatives that Muse S2 promoted and Muse P4 then "verified" [M]. Two Muse calls agreeing with a third Muse call bought no independence. The deterministic gate had to be tightened (Policy 11) to catch what an independent model family would likely have caught for free.
4. **The claim pair is the wrong unit of reasoning.** 1,289 claim pairs collapse to **348 idea pairs** (3.7×) [M]. Atomizing ideas into claims loses the context that resolves subjects and scope. **12 of 17** `ambiguous_primary` outcomes were "unlinked or uncertain subject" [R]. Pronoun and topic resolution failed because each claim was read without its siblings. The decomposition then forced P4 to re-read the full sources anyway, so the model saw each source several times.
5. **The routing qualification contract cannot be met in practice.** `cg2-drex-selective.4` requires zero errors in 80 negatives per language and zero errors in **118 decisions per positive kind per language**. That is up to 14 strata, roughly 1,650 positives, with no tolerance for a single mistake [R, `drex-calibration.md`]. One error resets a stratum. The contract asks "is Drex always right?" when the routing decision only needs "would the expensive path have found something real here?" The practical effect was universal S2.

**What to do next.** Evolve into **CGv2.5**, an *agreement cascade with an evidence-producing reasoner and progressive publication* (Section H). It keeps the native foundation and Drex. It removes universal S2 and same-model P4. It moves reasoning from claim pairs to idea pairs and takes claim extraction off the critical path. The first two steps are low-risk and can land before the competition: a provider-aware concurrent scheduler, and confidence-gated negatives with a randomized audit. On retained data they would cut the 40-idea LLM workload from ~1,400 calls to roughly 40–80, and wall-clock from ~1 hour to a few minutes [E].

**Final recommendation: Evolve into CGv2.5** (Section L). This is not a rewrite. About 70% of the native code by responsibility stays. The parts replaced are the ones the evidence shows are hurting quality or latency.

---

## B. Current architecture map (as implemented, not as specified)

```mermaid
flowchart TD
  GUI[Connect All button] --> W[commands/graph_v2.rs worker loop<br/>one job at a time]
  W -->|step_evolution| J[claim_evolution lease<br/>one source job]
  J --> P1{claims complete?}
  P1 -->|no| X[Muse P1 extraction<br/>1 call / idea, 95 s timeout]
  X --> DEF[job returns Deferred<br/>re-queued]
  DEF --> W
  P1 -->|yes| E[OpenAI embeddings<br/>object + claim vectors]
  E --> R[discovery v2: BM25 + cosine + RRF<br/>quotas, object→claim expansion<br/>≤128 candidates]
  R --> RUN[begin_semantic_run<br/>frozen manifest]
  RUN --> S1[Drex Max v1.1<br/>batch ≤3 claim pairs<br/>sequential]
  S1 --> RT{router}
  RT -->|uncalibrated_confidence<br/>= every candidate| S2[Muse S2<br/>batch = 1, sequential]
  S2 -->|positive| P4a[Muse P4 blinded reading]
  P4a --> P4b[Muse P4 proof / assessment]
  P4b --> G[native gate: citations, roles, subject link,<br/>modality, rivals, Policy 11 witnesses]
  G --> ST[(SQLite: relations, history,<br/>observations, ledgers)]
  ST --> UI[Connections: Suggested / Grounded / Deferred]
```

Facts verified in code:

| Fact | Where | Consequence |
|---|---|---|
| The worker loop awaits one `step_evolution` at a time. | `commands/graph_v2.rs:606-680` | No cross-source parallelism. |
| Each stage loop reserves one request, awaits it with 50 ms polling, finishes it, then reserves the next. | `graph_v2_classification_runtime.rs:61-200` | No intra-source parallelism. |
| S2 `max_batch: 1`, Drex `max_batch: 3`. | `providers/graph_app.rs:78`, `providers/graph_drex.rs:51` | 1 HTTP round-trip per S2 decision. |
| Extraction returns `Deferred`. The next lease does retrieval. | `storage/graph_v2_evolution.rs` `run_evolution` | All 40 extractions ran before the first S2 call (11:35–11:44, then S2 from 11:44:49) [M]. |
| The policy has `calibration: null`. Every valid S1 answer gains `uncalibrated_confidence` and escalates. | clean-room `cg2_semantic_runs` manifest. Every observation's `route.reasons`. | 100% S2 rate. |
| `MAX_CANDIDATES = 128` per source job. | `storage/graph_v2_evolution.rs:31` | Linear, bounded discovery (good). |
| Verification stack ≈ 3,200 lines (`verification.rs`, `proposition_contract.rs`, `semantic_contract.rs`, `graph_v2_verification.rs`, `graph_verifier_wire.rs`). | `wc -l` | Large rule surface whose value is uneven (Section D). |

---

## C. Evidence-based failure analysis

### C1. Latency: what the clock actually shows [M]

From `latency-cleanroom.txt` and `latency-incremental.txt` (dispatch→response pairs in the protected provider audit):

| Run | Operation | n | p50 s | p95 s | max s | Busy s |
|---|---|---:|---:|---:|---:|---:|
| Clean-room (24 Nov) | P1 Muse extraction | 39 | 11.8 | 18.1 | 20.8 | 483 |
| | S2 Muse classification | 373 | 4.7 | 7.6 | 12.9 | 1,849 |
| | P4 Muse (v4 wire) | 35 | 7.9 | 12.4 | 14.7 | 277 |
| Incremental (23 Nov) | S2 Muse | 493 | 3.1 | 7.3 | 20.8 | 1,860 |
| | P4 Muse | 78 | 6.1 | 14.4 | 22.2 | 558 |
| Phase 2A | Drex request | 98 | 0.53 [R] | — | — | — |

| Run | Wall clock | Max Muse requests in flight | Seconds with zero Muse in flight |
|---|---|---:|---:|
| Clean-room to cancellation | 11:35:29 → 12:34:27 (59 min) | **1** | 927 |
| Incremental | 17:50:13 → 18:44:26 (54 min) | **1** | 835 |
| Original full run | ~13:11:51 → 14:21 first queue, 14:25 with recovery (~70 min) [R] | not exported | — |

Critical path in the clean-room run: P1 barrier (8 min 49 s, serial) → per-source {embedding, retrieval, Drex ×~4, S2 ×~9, P4 ×~1} serial chains. **Time to first verified relationship: ~18 minutes** (first P4 dispatch at 11:53:32) [M]. The gaps with nothing in flight hold Drex, embeddings, retrieval and SQLite work. These were not separately timestamped in the retained exports, so they cannot be split further.

**The arithmetic that explains the three-hour projection.** Wall clock ≈ Σ(request latency) + native gaps, because concurrency = 1. Removing seriality alone, at a conservative 6 concurrent Muse requests, turns the clean-room's 2,612 Muse-busy seconds into ~7–8 minutes [E]. Removing universal S2 removes ~90% of the remaining S2 busy time [E, from C2 counts]. Neither change touches semantics.

Provider throttling did not appear in the retained runs (no `provider_throttled` outcome). That does not prove OpenCode Go quotas allow concurrency 6–8. It must be measured (Section I2).

### C2. System One / System Two [M]

Routing replay across every retained S1/S2 pair (`routing-replay.txt`). "Disagree" = S2 not `no_relation`, abstentions included. Upper bound = one-sided 95% Clopper–Pearson on the disagreement rate.

| Corpus (S2 model) | Drex negatives with p(no_rel) ≥ 0.80 | S2 disagree | ≥ 0.95 | S2 disagree | Upper 95% @0.95 |
|---|---:|---:|---:|---:|---:|
| Muse full, original + incremental (Muse) | 1,171 / 1,286 S2 calls (91%) | 17 | 976 (76%) | 4 | 0.94% |
| Earlier Luna project (Luna) | 731 / 774 (94%) | 6 | 621 (80%) | 2 | 1.01% |
| Clean-room partial (Muse) | 349 / 373 (94%) | 3 | 302 (81%) | 0 | 0.99% |

Joined with the independent source review of all 31 original-run positives (`semantic-audit-2026-11-23/p4-review.md`):

| Route the candidate took | Reviewed positives | Source-supported | Unsupported / incorrect | Ambiguous / disputed |
|---|---:|---:|---:|---:|
| Drex positive, S2 kept same kind+direction | P12, P20, P21, P25, P29 (+ G03–G06, G11, G12 in the incremental Grounded set) | **all with a verdict are supported** | 0 | 0 |
| Drex negative, p(no_rel) ≥ 0.80, S2 promoted | P05, P09, P14, P15, P23, P24, P26, P27, P28 | **0** | 5 | 4 |
| Drex negative, p(no_rel) < 0.80, S2 promoted | P01–P04, P06–P08, P10, P11, P22, P30, P31 | P07 (plus lineage cluster P01/P08/P10 partly) | P02, P03, P11 | rest |
| Drex positive, S2 changed it | P13, P16, P17, P18, P19 | P19 lineage correction valid | P18 (S2 wrong), P17 (S2 role error) | P13, P16 |

Origins of all 13 historical Grounded relations (joined via relation payload → candidate, [M]):

| Grounded verdict (source review) | Drex | Drex p(no_rel) | Muse S2 |
|---|---|---|---|
| 6 defensible (G03–G06, G11, G12) | **positive, same kind** | 0.006–0.184 | agreed |
| 2 disputed (G01, G02) | negative | 0.43, 0.51 | promoted |
| 5 incorrect (G07–G10, G13) | negative | 0.55–0.81 | promoted |

**Interpretation, with caveats.** These are small, non-blinded, assistant-reviewed samples, not a gold benchmark. Still, the pattern is consistent across every cut: **Drex+Muse agreement predicted correctness. Muse-only promotions produced every false Grounded edge. Muse promotions of confident Drex negatives were never correct.** Drex's raw 784/796 negative rate is not evidence of poor recall. The evidence instead points at retrieval for misses: 6 of 14 reference relations never reached S1 before discovery v2 [R].

Answers to the eleven routing questions:

1. *Why routing remains unqualified:* the receipt contract requires zero-error strata at sizes no development corpus has reached (Section A5), and no reviewed receipt exists. The code path for bypass exists and is tested. The gate is the evidence contract, not the engineering.
2. *Evidence that would permit safe selective routing:* a risk bound on **missed relations among skipped negatives**, measured on independently adjudicated, stratified samples (Section I1). It does not need per-kind positive accuracy, because positives are never bypassed in the proposed design.
3. *Is Drex confidence useful?* Yes as a *ranking* signal. Phase 2A: 27/27 correct at ≥ 0.90, 16/47 below 0.50 [R]. Live data: disagreement concentrates sharply below 0.8 [M]. It is not a calibrated probability, and the Phase 2A Brier score (0.17) says so. Use `p(no_relation)` and margin for negatives. Do not use raw confidence for positives.
4. *Are existing records enough for initial analysis?* Yes for **design and threshold selection**, as done above: 2,433 paired decisions over 2 S2 models. No for **qualification**, because S2 agreement is not truth and the pairs are not independently labeled.
5. *How much adjudication is needed?* ~600 adjudicated negatives near and above the threshold plus ~300 positives for the reasoner and verifier. Detail in Section I.
6. *Class-specific thresholds?* For negatives, a single `p(no_relation)` threshold is enough. Positives should never be bypassed. Class-specific depth belongs to *verification*: contradicts, supersedes and depends_on get stronger checks (Section H4).
7. *Different policies for negatives and positives?* Yes. That is the core of the design. Negatives close cheaply, with audit. Positives always get an evidence-producing reasoner.
8. *Do retrieval strength and disagreement signals help?* Plausibly. Single-channel lexical-only hits and mixed-language pairs are priority audit strata. This is unmeasured. Add them as audit strata first and promote them to routing features only after the audit shows a lift.
9. *Mandatory escalation by predicate?* Yes for any **positive** `contradicts`, `supersedes`, `depends_on`: these produced all 5 false Grounded edges. Drex negatives with prerequisite or replacement cue words ("requires", "instead of", "вместо", "изисква", "заменя") should escalate regardless of confidence. That lexicon is cheap and native.
10. *Randomized negative audit?* Yes. 3–5% routine, 15–25% for mixed-language and cue-word strata, sent to a **different model family** and periodically to a human. The Horvitz–Thompson machinery already exists in P3.
11. *Different S1?* Not yet. Drex costs ~$0.0001 per request and ~0.5 s, returns full distributions and is strong on negatives (18/19 correct in Phase 2A). It is weak on fine positive kinds: extends 0/10 exact, derived_from 1/10 [R]. In the proposed design Drex is only a *negative filter and a second vote*, a role its evidence supports. Revisit it after the benchmark exists. A local multilingual cross-encoder NLI model is the main challenger (Section E).

### C3. Verification [R + M]

- Of 13 old-policy Grounded relations: 6 defensible, 2 disputed, 5 incorrect [R, `verification-correctness-2026-11-23/REPORT.md`]. Policy 11 offline replay: 13 → 7 admitted, all 5 false ones blocked, 1 defensible held (G12) [R].
- The failures were *semantic*: different actions read as contradictions, a scope sentence read as an opposing commitment, historical observations used as supersession endpoints. Each passed citation, role and proof-field checks. **Exact quotation and filled proof fields did not establish semantic truth.** That is the expected result when the proposer and the verifier are the same model.
- Rules that demonstrably help: exact span and revision binding; the Policy 11 *selected-proposition witness* for contradiction (same action, overlapping scope) and supersession (old endpoint must be a governing rule).
- Rules that demonstrably suppress valid relations: token-prefix predicate equality for `extends` (P16: a Bulgarian/English translation cannot pass); the `Link` enum mismatch, where observation and rationale both map to `supports` yet force `semantic_interpretation_mismatch` (P21, P25); modality equality to *projections* (inherits P1 errors); the new lexical action alignment (multilingual recall risk acknowledged by its authors).

### C4. Retrieval [R]

The original ranker selected 62/3,068 mixed-language pairs against 400/1,654 English pairs. Semantic-only rank-one hits lost RRF to pairs with both lexical and semantic votes. Object nominations consumed slots without producing pairs. Discovery v2 fixed the measurable part: 13/14 reference relations selected, mixed pairs 44 → 137 [R]. The remaining structural issue is that contradiction, dependency and supersession are not similarity relations. They need relation-aware channels (Section H3).

---

## D. Component necessity audit

| Component | Verdict | Why |
|---|---|---|
| Revision binding, membership/permission generations, publish-time rechecks | **Keep (mandatory)** | Correctness and privacy invariants. Not negotiable. |
| Durable reservations, ledgers, unknown-attempt no-resend, provider audit | **Keep (mandatory)** | Accounting integrity. Must become concurrency-safe (it already uses an authoritative writer). |
| Exact source-span citation validation | **Keep** | Cheap and deterministic. Prevents fabricated evidence. Necessary but not sufficient. |
| P1 Muse claim extraction on the critical path | **Move off the critical path, then A/B against deterministic segmentation** | 9-minute serial barrier [M]. 1/40 and 3/40 extraction failures [R/M]. Loses subject context (C2/C3). Its retrieval value can be had from sentence/clause vectors. Its evidence value comes better from the reasoner's quotes. |
| Object + claim embeddings, BM25, RRF, quotas (discovery v2) | **Keep, simplify** | v2 is measurably better. Replace claim vectors with sentence vectors if P1 leaves the critical path. Add relation-aware channels. Keep RRF with a guaranteed dense-only quota for cross-language pairs. |
| Drex S1 | **Keep, reduce role** | Negative filter plus independent second vote. Cheap and fast. Its confidence ranks well for negatives [M]. |
| Muse S2 on every candidate | **Remove** | ~90% of LLM calls. Zero supported recoveries in the confident region. Source of every false Grounded edge [M]. |
| Muse P4 blinded reading + proof (same model as S2) | **Replace** | Correlated with S2. Two extra calls per positive. Replace with (a) one evidence-producing reasoner call and (b) cross-family verification only for high-impact kinds. |
| Deterministic semantic gate (~3.2k lines) | **Simplify to ~6 rules** | Keep span/revision checks, Policy 11 witnesses for contradicts/supersedes, distinct-object, direction-role sanity and the cue-word escalation lexicon. Remove lexical predicate-prefix equality, link-granularity mismatch and projection-modality equality as *blocking* rules. Demote them to explanation signals. |
| Suggested / Grounded / Trusted vocabulary | **Replace** | Users cannot tell "Grounded" (5/13 wrong) from correct. Use the evidence-based tiers in H5. |
| Seven predicates | **Keep in storage, group in UI** | The ontology is well defined and the benchmark needs it. Users see four families: *same idea* (duplicates/extends), *supports/derived* (supports, derived_from), *conflict/replacement* (contradicts, supersedes), *requires* (depends_on). |
| Receipt-gated calibration (`cg2-drex-selective.4`) | **Replace** | Swap for a risk-control protocol on negatives (I1). Keep the receipt mechanism (binding to descriptor/prompt/policy), which is good. |
| Serial worker | **Replace** | Provider-aware concurrent scheduler (H6). |

---

## E. Technical research (separating finding from speculation)

All entries are **[L]**. They are recalled from the literature and model documentation, not re-fetched in this session. Verify each against its primary source and model card before adoption.

| Topic | Relevant established technique | What it means for Arthur |
|---|---|---|
| Cascades / cost-aware routing | FrugalGPT (Chen, Zaharia, Zou 2023), RouteLLM (Ong et al. 2024): send queries to a cheap model and escalate on a learned or confidence signal. Large savings at matched quality are typical **when the cheap model's confident region is reliable.** | Arthur's data shows exactly that for negatives (C2). |
| Selective classification | Geifman & El-Yaniv 2017: choose a threshold to bound selective risk with a confidence guarantee on held-out data. Risk–coverage curves. | The right framing for the negative gate: bound risk on *skipped negatives*, not per-kind accuracy. |
| Distribution-free risk control | Learn-then-Test (Angelopoulos et al. 2021), Conformal Risk Control (Angelopoulos et al. 2022): pick thresholds with finite-sample guarantees on a monotone loss, tolerating non-zero errors. | Replaces the "zero errors in 118 per stratum" rule with a statistically valid, attainable gate. |
| Multilingual retrieval | BGE-M3 (Chen et al. 2024): one model producing dense, sparse (lexical-weight) and multi-vector (ColBERT-style) outputs, strong cross-lingual retrieval, open weights, ~568M params. multilingual-E5 (Wang et al. 2024). Qwen3-Embedding (2025) family. | A local BGE-M3-class model can replace or augment `text-embedding-3-small`. It could also supply the sparse channel, removing the language-dependent BM25 skew. Bulgarian coverage must be measured, not assumed. |
| Cross-encoder reranking | bge-reranker-v2-m3 and similar multilingual cross-encoders. Rerank a top-50 to a top-10 at ~10–50 ms per pair on Apple Silicon (estimate). | A better precision filter than RRF score for choosing which idea pairs the reasoner sees. |
| NLI | XNLI-trained mDeBERTa-v3 cross-encoders (e.g. MoritzLaurer's multilingual NLI models): entailment/contradiction/neutral, multilingual, ~280M params, CPU-feasible. | Good as a *contradiction and duplicate screen* and as an independent-family vote. Not sufficient for depends_on/derived_from/supersedes, whose semantics are outside NLI. |
| Evidence-grounded relation extraction | DocRED (Yao et al. 2019) evidence sentences. FEVER / SciFact claim verification: label + rationale sentences, evaluated jointly. | Supports "classify + cite in one pass, then validate citations natively" (option A in the brief). Joint label+evidence scoring is the right metric. |
| Self-verification limits | Multiple studies find same-model self-critique adds little and can increase confident errors, while heterogeneous-model agreement is more informative. | Matches Arthur's G07–G13 pattern. Prefer cross-family votes. |
| Small local generative models | 3–9B instruction models (Qwen3, Gemma 3, Llama 3.x class) run at usable speed on M-series Macs via MLX/llama.cpp. Fine-tuning on a few thousand labeled pairs is routine with LoRA. | Feasible *later* as a distilled specialist (Architecture D), once Arthur owns an adjudicated dataset. Not a pre-competition move. |

**Verified finding vs speculation.** The C2 routing data and the Grounded-origin table are verified on Arthur's own records. Whether BGE-M3, a cross-encoder or an NLI model beats the current stack on *Arthur's* Bulgarian/English ontology is **unmeasured speculation** until the Section I benchmark exists.

---

## F. Competing architectures

Common invariants for all designs: revision binding, permission/consent boundaries, durable accounting, exact-span validation, no fabricated outcomes, and visible incompleteness.

### Architecture A — Optimized existing CGv2

Same stages. Changes: concurrent scheduler; Drex negatives at p(no_rel) ≥ τ close without S2 (audit 5%); S2 batch 3–5; P4 merged into one call; P1 pipelined.

```mermaid
flowchart LR
  P1[Muse P1] --> P2[embed+retrieve] --> S1[Drex] -->|neg ≥ τ| N[close + audit]
  S1 -->|else| S2[Muse S2] -->|pos| P4[Muse P4 single call] --> G[full native gate] --> DB[(SQLite)]
```

- 40-idea requests [E]: 40 P1 + 40 embed + ~430 Drex + ~117 S2 + ~40 P4 ≈ **670** (vs 2,050 historical across both runs).
- Latency [E]: ~8–12 min cold at concurrency 6. Single idea ~35–60 s.
- Keeps: same-model correlated verification, claim-pair unit, P1 barrier semantics, 3.2k-line gate.
- Failure modes: false Grounded from S2-only promotions persist (now fewer). Subject-context loss persists.
- Effort: ~1–2 weeks. Migration trivial. Maintenance burden stays high.

### Architecture B — Lightweight specialist cascade

Local multilingual embedder + cross-encoder reranker + NLI screen + Drex. A cloud LLM only for escalations. P1 and P4 retained but reduced.

```mermaid
flowchart LR
  T[idea text] --> SEG[sentence segmentation] --> EMB[local BGE-M3 dense+sparse]
  EMB --> RR[cross-encoder rerank top-k] --> NLI[mDeBERTa NLI screen] --> S1[Drex]
  S1 -->|confident neg| N[close + audit]
  S1 -->|pos/uncertain| LLM[cloud LLM classify] --> P4[cloud verify] --> DB[(SQLite)]
```

- Requests [E]: ~80–150 cloud calls per 40 ideas. Local compute ~1–3 min on M-series.
- Latency [E]: 3–6 min cold. Single idea 10–25 s.
- Risks: three new local models to package, qualify and update (~2–3 GB). NLI does not cover 4 of 7 predicates. More moving parts, not fewer.
- Effort: 4–6 weeks plus model qualification.

### Architecture C — Unified evidence-producing semantic engine

No P1, no S1, no separate P4. Object-level retrieval. One strong LLM call per (focus idea, top partner ideas) returns relations, direction, exact quotes, scope, rival interpretation and confidence. Native code validates quotes.

```mermaid
flowchart LR
  T[idea] --> EMB[object+sentence embed] --> R[retrieve top-k ideas]
  R --> LLM[one reasoner call / focus idea<br/>relations + quotes + scope + rivals] --> V[native span validation] --> DB[(SQLite)]
```

- Requests [E]: ~40–60 reasoner calls per 40 ideas (≈ 1–1.5 per idea).
- Latency [E]: 2–4 min cold. Single idea 10–20 s.
- Risk: **no independent vote.** All semantic judgment rests on one model, which is exactly the failure that produced every false Grounded edge. Every candidate idea pair hits the expensive model, so cost scales with k × N at LLM prices.
- Effort: ~3 weeks. Simplest code.

### Architecture D — Clean-sheet local-first specialist

A fine-tuned small multilingual model (3–9B, LoRA) on device performs classification with evidence, distilled from adjudicated data and cloud-reasoner outputs. Cloud is used only for optional deep verification.

- Requests [E]: ~0 cloud calls in the common path.
- Latency [E]: 1–3 min cold on M2/M3 for 40 ideas (≈ 350 idea pairs × 0.3–0.6 s). Single idea 3–8 s.
- Risk: **no training data exists yet.** Quality is unknown. Bulgarian capability of small models varies. Model shipping/updating burden. 3–6 months.
- This is the right *destination* for privacy and cost, and the wrong *starting point*.

### Architecture R — CGv2.5 agreement cascade (recommended; full design in H)

Drex as a cheap negative filter and vote. One evidence-producing reasoner call per escalated **idea pair** (batched per focus idea). Cross-family verification only for high-impact or disagreeing positives. Progressive publication. Claim extraction off the critical path.

- Requests [E]: 40 P1 (background) + ~3 embed batches + ~430 Drex + **~34–60 reasoner** + ~10–20 verifier ≈ **520–550**, of which **~45–80 are LLM calls** (vs ~1,425 Muse calls historically).
- Latency [E]: first typed relationship ~60–90 s, full 40-idea bounded discovery ~3–5 min at concurrency 6. Single new idea ~15–30 s typed, < 2 s for "related ideas" from embeddings.

---

## G. Quantitative comparison

### G1. Workload basis [M]

Original + incremental Muse project: 40 ideas, 1,289 claim pairs, **348 idea pairs**. Drex positives or negatives below 0.8: **117 claim pairs in 34 idea pairs**. Per idea that is ~32 claim pairs, ~8.7 idea pairs and ~0.85 escalated idea pairs.

### G2. Scaling [E]

Discovery is bounded per source (≤128 candidates), so work is linear in N for a fixed per-idea k. Using the measured per-idea rates:

| Ideas | Claim pairs (Drex input) | Drex requests (batch 3) | Idea pairs | Escalated idea pairs → reasoner | Historical design: S2 calls | CGv2.5 LLM calls |
|---:|---:|---:|---:|---:|---:|---:|
| 10 | ~200 (capped by all-pairs) | ~70 | ~40 | ~8 | ~200 | ~10–15 |
| 40 | 1,289 [M] | ~430 | 348 [M] | 34 [M] | 1,289 [M] | ~45–80 |
| 100 | ~3,200 | ~1,070 | ~870 | ~85 | ~3,200 | ~110–180 |
| 1,000 | ~32,000 | ~10,700 | ~8,700 | ~850 | ~32,000 | ~1,000–1,500 |
| 10,000 | ~320,000 | ~107,000 | ~87,000 | ~8,500 | ~320,000 | ~10,000–14,000 |

At 1,000+ ideas, a full cold start is a batch job in any design. The product requirement there is *incremental*: a new idea costs ~32 Drex pairs (~11 requests) and ~1 reasoner call regardless of N, given ANN retrieval (HNSW) instead of brute-force cosine. Brute force stays acceptable to ~10k vectors × 1,536 dims (~60 MB, single-digit ms on Apple Silicon) [E].

### G3. Comparison table

| | A Optimized | B Specialist cascade | C Unified | D Local-first | **R CGv2.5** |
|---|---|---|---|---|---|
| LLM calls / 40 ideas [E] | ~200 | ~80–150 | ~40–60 | ~0 | **~45–80** |
| Total requests / 40 ideas [E] | ~670 | ~550 + local | ~85 | local | **~520–550** |
| Cold 40-idea wall clock [E] | 8–12 min | 3–6 min | 2–4 min | 1–3 min | **3–5 min** |
| Time to first typed relation [E] | 2–4 min | 60–120 s | 30–60 s | 10–30 s | **60–90 s** |
| Single new idea, typed [E] | 35–60 s | 10–25 s | 10–20 s | 3–8 s | **15–30 s** (related: < 2 s) |
| Independent vote on positives | No (same model) | Partial | **No** | No | **Yes** (Drex + reasoner, cross-family for high-impact) |
| Quality evidence | Moderate (same as today) | Low (unmeasured models) | Low–moderate | **None yet** | Moderate (C2 agreement data) |
| New dependencies | none | 3 local models | none | trained model | optional 2nd provider |
| Implementation | 1–2 wk | 4–6 wk | ~3 wk | 3–6 mo | **4–6 wk** (phased) |
| Maintenance | High | High | Low | Medium–high | Medium |

### G4. Weighted decision matrix

Scores 1–5. Uncertainty: **H**igh / **M**edium / **L**ow.

| Criterion (weight) | A | B | C | D | R |
|---|---|---|---|---|---|
| Semantic quality (35%) | 3 (M) | 3.5 (H) | 3 (M) | 2.5 (**H**) | 4 (M) |
| Latency (25%) | 3 (L) | 4 (M) | 3.5 (M) | 4.5 (H) | 4.5 (M) |
| Cost (15%) | 3 (L) | 4 (M) | 2.5 (M) | 5 (M) | 4 (L) |
| Scalability (10%) | 3 | 4 | 2 | 4.5 | 4 |
| Simplicity (10%) | 1.5 | 2 | 4.5 | 3 | 3.5 |
| Reliability/maintainability (5%) | 3 | 3 | 3.5 | 2.5 | 3.5 |
| **Weighted (owner weights)** | 2.85 | 3.57 | 3.12 | 3.62 | **4.05** |

Sensitivity [computed]:

| Weighting | A | B | C | D | R |
|---|---|---|---|---|---|
| Quality 50% | 2.90 | 3.56 | 3.10 | 3.34 | **4.04** |
| Latency 40% | 2.88 | 3.67 | 3.19 | 3.84 | **4.13** |
| Cost 30% | 2.93 | 3.70 | 2.95 | 3.88 | **4.05** |
| Simplicity 25% | 2.62 | 3.30 | 3.35 | 3.48 | **3.95** |
| Equal weights | 2.75 | 3.42 | 3.17 | 3.67 | **3.92** |

R wins under every weighting tried. D is closest when latency or cost dominates. Its lead there depends on a quality score with the highest uncertainty: no Arthur-specific training data exists. That is why D is the long-term destination of R's roadmap, not a competitor to it.

**Are the owner weights appropriate?** Mostly. I would treat *false-positive rate on displayed typed relations* as a gating constraint rather than a weighted term, the same way source integrity is. A fast graph that shows wrong "contradicts" edges damages trust more than a slow one. Under that constraint, C and D (no independent vote, or unmeasured quality) fail the gate today regardless of score.

---

## H. Recommended architecture — CGv2.5 agreement cascade

### H1. Data flow

```mermaid
flowchart TD
  ED[idea created/edited<br/>revision r] --> SEG[deterministic segmentation<br/>sentences/clauses + spans]
  SEG --> EMB[embed object + segments<br/>batched, 1 request]
  EMB -->|< 2 s| REL[Tier 0: 'Related ideas'<br/>similarity only, untyped, clearly labeled]
  EMB --> RET[discovery v2.5: dense + sparse + relation-cue channels<br/>→ top idea pairs, segment pairs]
  RET --> D[Drex on segment/claim pairs<br/>batched, concurrent]
  D -->|all pairs of an idea pair confident-negative<br/>and no cue words| NEG[close as no_relation<br/>+ stratified audit sample]
  D -->|any positive / uncertain / cue| RS[Reasoner: 1 call per focus idea<br/>with its escalated partner ideas<br/>full source text, returns relation, direction,<br/>exact quotes, scope/conditions, rival, confidence]
  RS --> NV[native validation: spans, revision, roles,<br/>Policy-11 witnesses for contradicts/supersedes]
  NV --> AG{Drex vote agrees<br/>with reasoner kind+direction?}
  AG -->|yes, low-impact kind| PUB1[Tier 2 'Agreed' - publish]
  AG -->|yes, high-impact kind| XV[cross-family verifier<br/>or local NLI for contradicts]
  AG -->|no| PUB2[Tier 1 'Possible' - shown on demand<br/>with both readings]
  XV -->|confirms| PUB1
  XV -->|rejects/unsure| PUB2
  PUB1 --> USER[user Accept / Reject → Tier 3 'Confirmed'<br/>and labeled data for calibration]
  PUB2 --> USER
  NEG -.audit.-> AUD[different-family model + periodic human review<br/>→ HT miss-rate estimate]
  ED -.background.-> P1[optional claim extraction<br/>for retrieval A/B and analytics]
```

### H2. Component responsibilities

| Component | Responsibility | Model | Notes |
|---|---|---|---|
| Segmenter (native) | Deterministic sentence/clause spans with byte offsets. Replaces P1 as retrieval granularity. | none | Removes the extraction barrier and the irreversible-interpretation dependency. P1 stays available behind a flag until the A/B in I1 decides. |
| Embedding | Object + segment vectors, batched per idea. | `text-embedding-3-small` now. Evaluate BGE-M3 local. | Locked project identity preserved. |
| Discovery v2.5 | Existing channels + dense-only cross-language quota + relation-cue channel (H3). Output: idea pairs with their top segment pairs. | none | Same `MAX_CANDIDATES` bound. Do not raise K. |
| Drex | Negative filter. Vote on kind/direction for positives. | Drex Max v1.1 | Batch up to the provider's limit. Run concurrently. |
| Reasoner | The only semantic proposer. Sees both full sources once and returns typed relations with quotes, scope, the strongest rival and why it loses. | Muse (current) or a stronger model. Selectable. | Replaces S2 + P4 reading + P4 proof (3 calls → ≤1 call per focus idea). |
| Native validator | Spans exact, revision current, distinct objects, direction-role sanity, Policy 11 witnesses for contradicts/supersedes. | none | ~6 rules. Everything else becomes explanation metadata. |
| Cross-family verifier | Only for high-impact positives (contradicts, supersedes, depends_on) and Drex-reasoner disagreements the user opens. | a different provider family, or local NLI for contradicts/duplicates | Gives the independence that same-model P4 lacked. |
| Audit | Stratified random sample of closed negatives → different-family model. Periodic human batch. | as above | Feeds the risk estimate and drift alarms. |
| Storage/GUI | Existing P5 schema plus tier/vote fields. | — | History preserved. |

### H3. Retrieval for relations that are not similar

- **Contradiction/supersession cue channel.** Native bilingual lexicon for replacement and negation ("instead of", "no longer", "replaces", "retired", "вместо", "вече не", "заменя", "отменя") plus same-object vocabulary overlap. A hit forces the idea pair into candidates and blocks the confident-negative shortcut.
- **Requirement channel.** "requires", "only if", "must … before", "изисква", "само ако", "преди да".
- **Evidence channel.** Measurement and test markers (numbers + "test", "pilot", "replay", "тест", "пилот") paired with policy-like targets.
- **Actor/action index (later).** The reasoner already emits subject/action/scope for relations it proposes. Persist those as a lazily built structured index for future contradiction retrieval. No new model call is needed to build it.
- Keep the guaranteed dense-only quota so cross-language pairs are not starved by RRF (the measured v1 failure).

### H4. Routing policy

1. A Drex negative closes without the reasoner **only if** every segment pair of that idea pair has `p(no_relation) ≥ τ` *and* no cue channel fired. Start τ = 0.90 during qualification (more conservative than the 0.80 suggested by data). Lower it only through the I1 protocol.
2. Everything else in that idea pair goes to the reasoner, batched per focus idea.
3. A reasoner positive is **Agreed** when Drex's top positive vote matches kind and direction, or Drex is inside a qualified confusion pair (e.g. supports↔derived_from) that the benchmark shows is benign. Otherwise it is **Possible**.
4. Every high-impact kind requires a cross-family check before Agreed, whatever the votes.
5. Audit: 5% routine; 20% mixed-language, single-channel and near-threshold (τ ≤ p < τ+0.05) strata.

### H5. User-facing status (replaces Suggested / Grounded / Trusted)

| Tier | Meaning | Default visibility |
|---|---|---|
| Related | Similar ideas, no relation type claimed | Map sidebar only |
| Possible | One model proposes a typed relation with validated quotes. Readings disagree or the kind is unverified high-impact. | Shown dimmed, on demand |
| Agreed | Two independent signals agree, quotes validate, high-impact kinds cross-checked | Shown as a relationship |
| Confirmed | User accepted | Solid edge, never re-litigated unless the source changes |

Every tier shows its quotes and the reason. "Analysis still running for N ideas" stays visible until bounded discovery completes.

### H6. Scheduler

- Replace the serial loop with a stage-pipelined job graph: segment → embed → retrieve → Drex → reasoner → verify, with per-provider semaphores (start at Muse 4, Drex 8, OpenAI embed 4) and adaptive backoff on 429/quota.
- Reserve and settle per request, as today. The ledger already serializes through one writer, so concurrency changes nothing about crash semantics. The no-resend rule for unknown attempts stays.
- Priority: the edited or new idea first, then its neighbours, then the cold-start backlog. Publish results per idea pair as they settle (streaming).
- Cross-source batching: reasoner batches are formed per focus idea, so each source text is sent once per batch instead of once per claim pair (median S2 input was 1,752 tokens for a single pair [M]).

### H7. Incremental updates

- Edit → new revision → re-segment. Unchanged segment hashes keep their vectors and Drex outcomes (the completed-assessment reuse guard from `5fd8a81` generalizes to segment pairs).
- Relations whose quoted spans no longer exist go stale. Relations whose spans survive verbatim are revalidated cheaply (span + revision) and keep their tier, unless the reasoner input actually changed.
- User Confirmed/Rejected decisions are preserved and are never overwritten by models.

### H8. Expected failure modes

- **Drex confident on a true relation** (missed edge). Bounded by τ, cue channels and audit. Its rate is measured, not assumed.
- **Reasoner hallucinated relation with valid quotes.** Contained by the Drex vote (→ Possible) and by cross-family checks for high-impact kinds.
- **Correlated error between Drex and the reasoner.** Possible but not observed in the 6/6 agreed Grounded cases. Measured on the benchmark's agreed subset.
- **Provider quota under concurrency.** Adaptive semaphores and visible "throttled" state.

### H9. Cost [E]

Clean-room configured rates: Drex ~$0.00015 per request (25,291 µUSD / 168) [M]. Muse S2 Go allowance ~$0.00015 per call (0.055 / 375) [M]. At 40 ideas: ~430 Drex (~$0.06) + ~60 reasoner calls with larger context (~2–3× S2 tokens, ~$0.03) + ~20 verifier calls ≈ **$0.10**, versus ~$0.20–0.25 configured for the historical runs. Cost is not the binding constraint at this scale. Latency and quality are.

---

## I. Evaluation protocol

### I1. Semantic quality benchmark

**Dataset (frozen before any tuning; three disjoint splits by source family: fit 30%, validation 30%, held-out test 40%):**

| Stratum | Target families |
|---|---|
| Each of 7 kinds × {EN, BG, EN↔BG} × {explicit, implicit} | ≥ 12 per cell where meaningful (~450 positives) |
| Hard negatives: same subject, different action; same action, different scope; necessary vs sufficient; evidence vs lineage; supersession vs historical observation; topical twins | ~400 |
| Representative negatives sampled from real retrieval output (not hand-picked) | ~400 |
| Ambiguous / abstain-expected | ~80 |
| Revision cases: edit invalidates, edit preserves, translation edit | ~40 projects' worth of edit scripts |

Sources: the 40-idea corpus (regression only, never test), the 98-case Phase 2A set and 56-case development TSV (fit only), plus **new owner-authored projects** for validation and test. Two independent reviewers label kind, direction, evidence spans and abstention, with adjudication. Report Cohen's κ per kind. Leakage controls: family-disjoint splits; prompts and thresholds frozen before validation is opened; test opened once per release.

**Metrics:** retrieval recall@budget of gold idea pairs; per-kind precision/recall/F1 and macro-F1; direction accuracy; joint label+evidence accuracy (FEVER-style); displayed-false-positive rate per tier; abstention precision; risk–coverage curve for the negative gate; ECE for any score shown to users; escalation rate; LLM calls per idea; cost per correct relation; time to first useful result; end-to-end latency.

**Negative-gate qualification (replaces the zero-error receipt).** Use Learn-then-Test over a grid of τ. Loss = a missed gold relation among skipped idea pairs. Target: ≤ 3% missed-relation rate among skipped pairs, at δ = 0.1, per language group (EN, BG, mixed). With ~200 skipped gold-labeled pairs per group, an observed rate of ~1% certifies ≤ 3% [E]. Fit chooses τ; validation certifies it; test reports it.

**Acceptance gates (minimum, on held-out test):**

| Gate | A | R |
|---|---|---|
| Agreed-tier precision | ≥ 0.85 | ≥ 0.90 |
| High-impact (contradicts/supersedes/depends_on) Agreed precision | ≥ 0.90 | ≥ 0.95 |
| Gold-relation recall (Possible ∪ Agreed) | ≥ 0.60 | ≥ 0.65 |
| Missed relations among gate-skipped pairs | ≤ 3% (certified) | ≤ 3% (certified) |
| Bulgarian and mixed-language F1 within 0.10 of English | required | required |
| Direction accuracy on correct-kind positives | ≥ 0.90 | ≥ 0.90 |

These targets are proposals for the owner (Section K).

### I2. Performance qualification

- Replay harness with recorded provider latency distributions (the p50/p95 above) to tune semaphores offline.
- Live: one authorized 40-idea cold run and 10 edit cycles under CGv2.5, recording p50/p95/max per stage, queue wait, 429 counts, time to first relation, time to bounded completion.
- Concurrency ramp 1 → 2 → 4 → 8 on Muse with stop-on-throttle, to find the real OpenCode Go limit before choosing defaults.

### I3. Proposed SLOs (challenge to the owner targets)

| Target | Owner | Proposed | Basis |
|---|---|---|---|
| Single new idea | 2–10 s | **Related < 2 s. First typed relation 15–30 s.** | Reasoner p50 ~5–8 s plus Drex and embedding. 2–10 s typed needs local models (Architecture D). |
| Edit | 2–10 s | Unchanged-span relations instantly. Re-analysis 15–30 s. | Same. |
| 10 ideas | < 30 s | **< 60 s** to bounded completion | ~70 Drex + ~10 reasoner at concurrency 6. |
| 40 ideas | 1–3 min | **3–5 min** bounded. First relations < 90 s. | G3. |
| 100 ideas | < 10 min | **8–12 min** bounded | Linear scaling. Quota-dependent. |

---

## J. Migration roadmap

### Phase 0 — before the competition (1–2 weeks). No semantic contract change.

1. **Concurrent, provider-aware scheduler** (H6) behind a flag. Accept: offline replay identical outcomes; ledger invariants and fault tests pass; live 40-idea run ≤ 15 min with the *existing* semantics.
2. **Confident-negative gate as a diagnostic policy** at τ = 0.90 with 20% audit, recorded as `cg2.drex.negative-gate.diagnostic.1`. Skipped pairs remain visibly "closed by S1 (unaudited)". Accept: replay on the 2,433 retained pairs reproduces C2 counts; zero change to S1-positive paths.
3. **UI vocabulary:** rename Grounded → "Possible (model-checked)" and stop implying verification. Show "analysis running" honestly.
4. **Stop same-model P4 proof on S2-only promotions.** Show them as Possible with both readings. This saves calls and removes the measured false-Grounded path.

Rollback: flags. Historical records untouched (new policy versions only).

### Phase 1 — CGv2.5 core (3–4 weeks)

5. Reasoner operation (`cg2.reasoner.1`): batched per focus idea, full sources, structured output with quotes/scope/rival/confidence. Keep the old S2/P4 path selectable for A/B.
6. Simplified native validator (~6 rules). Old rules become explanation metadata. Keep Policy 11 witnesses.
7. Agreement tiers + DB fields (`tier`, `votes[]`, `verifier_family`), additive migration. Old rows map to Possible.
8. Relation-cue retrieval channels and segment-level vectors (P1 still runs in background).
9. Benchmark build (I1) in parallel. Owner reviewers.

Accept: benchmark gates for R; latency SLOs in I3; no regression in revision/permission tests.

### Phase 2 — qualification and independence (2–4 weeks)

10. Cross-family verifier for high-impact kinds (second provider or local NLI). Consent disclosure update.
11. Learn-then-Test certification of τ. Production negative gate.
12. P1 A/B: segment-only retrieval vs claim retrieval on recall@budget. Remove P1 from the default pipeline if segments are ≥ parity.

### Phase 3 — longer term (3–6 months)

13. Local embedding/reranker (BGE-M3-class) evaluation for privacy and latency.
14. Distilled local specialist (Architecture D) trained on Confirmed/Rejected user decisions and adjudicated data, introduced as a third vote before it is ever a sole decider.

**Preserve:** all ledgers, observations, relation history and provider audits. New operations get new version identifiers. Nothing historical is rewritten.

**Critical dependencies:** owner time for adjudication; OpenCode Go concurrency limits; choice of a second provider family.

---

## K. Owner decisions (only those that need the owner)

1. **Status vocabulary and default visibility.** Adopt Related / Possible / Agreed / Confirmed? Should Possible be visible by default or only on demand?
2. **Acceptable missed-relation risk** for the negative gate (proposed ≤ 3% at 90% confidence) and audit rates.
3. **Second model family** for cross-checks: which provider (new consent/disclosure) or local NLI only?
4. **Revised SLOs** in I3, particularly accepting 15–30 s for a typed relation on a single new idea.
5. **Adjudication budget:** two reviewers for ~1,300 labeled pairs (estimated 25–40 reviewer-hours each).
6. **Cancelled clean-room run:** recommend *not* resuming it as a qualification of the current pipeline. Keep it as evidence. Rerun a 40-idea qualification after Phase 0 step 1.
7. **Disputed cases** G01, G02 and cold-start contradiction: owner rulings become benchmark labels.

---

## L. Final recommendation

**Evolve into CGv2.5.**

Not "keep with targeted optimization": concurrency alone (Architecture A) fixes latency but leaves the correlated-verification error path that produced every false Grounded edge. Not "replace": the native foundation is the most valuable and best-tested part of the system, and a clean-sheet local model (D) has no data to stand on yet. Not merely "simplify": the change of reasoning unit (claim pair → idea pair) and the move to cross-family agreement are architectural, not deletions.

Answers to the fifteen challenge questions, briefly:

1. S1/S2 is right in spirit and wrong as implemented. The cascade should gate **negatives** and use agreement for **positives**. It should not run S2 on everything.
2. Drex is right as a negative filter and vote. It is weak as a fine-grained positive classifier.
3. P1 is not needed on the critical path. Its necessity at all is an A/B question.
4. No. The idea pair, with claims or segments as evidence pointers, is the right unit.
5. Seven predicates are fine for storage and evaluation. Group them into four families in the UI.
6. Yes. ~6 rules carry the measurable value.
7. Yes. Same-model reading + proof gave confidence without independence (5/13 wrong Grounded).
8. Span/revision binding and Policy 11 witnesses for contradicts/supersedes.
9. Predicate-prefix equality, link-granularity mismatch and projection-modality equality.
10. Eventually, as a vote and then a primary. Not without adjudicated data.
11. Yes, as the Phase 3 destination.
12. Yes. Deep verification for high-impact kinds and on demand.
13. No. Replace them with evidence-based tiers.
14. Yes. On retained data, quality improves (fewer S2-only false positives), latency drops by an order of magnitude and LLM calls drop ~20× [M for the counts, E for latency].
15. Evolve into CGv2.5.

---

## Appendix — reproduction

```sh
cd docs/architecture/cognitive-graph-v2/architecture-audit-2026-11-24
python3 -B tools/audit_latency.py ../cleanroom-paused-2026-11-24/snapshot/audit.json
python3 -B tools/audit_latency.py ../incremental-live-2026-11-23/additional-audit.json
# routing replay: copy the profile DB first; never open a live profile
cp "$HOME/Library/Application Support/dev.kaloyan.arthur.remediation-review-final/arthur.db" /tmp/rrf.db
python3 -B tools/s1s2_routing.py /tmp/rrf.db ../cleanroom-paused-2026-11-24/snapshot/cg2_semantic_observations.json /tmp/s1s2.json
```

Outputs from this audit are saved as `latency-cleanroom.txt`, `latency-incremental.txt` and `routing-replay.txt`. The Grounded-origin and P-case joins in C2 were produced with ad-hoc queries over the same DB copy, joining `cg2_claim_relations.payload` candidate IDs and the `p4-review.md` candidate IDs to Drex `probabilities.no_relation`.
