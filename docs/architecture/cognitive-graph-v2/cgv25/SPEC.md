# CGv2.5 — Agreement Cascade: architecture specification

Status: **approved direction, specification v1** · 24 November 2026 · supersedes nothing yet. CGv2 remains the shipped implementation until each phase gate in [ROADMAP.md](ROADMAP.md) is passed.

Inputs: the [independent architecture audit](../architecture-audit-2026-11-24/REPORT.md) and the owner review of 24 November 2026. The owner revisions are binding and are restated in §1.

---

## 1. Binding principles

1. **Seven visible relation kinds.** `duplicates`, `extends`, `depends_on`, `contradicts`, `derived_from`, `supersedes` and `supports` stay individually visible in the UI, each with its own name, direction and explanation. Grouping may help filtering. It never replaces a kind.
2. **Agreement raises reliability. It does not establish truth.** "Agreed" means that independent signals converged on the same kind and direction and that the cited evidence validated. It never means "true". Wording, metrics and acceptance gates follow from this.
3. **Recall is measured twice.** Skipped-negative risk (how often a closed negative hid a relation) and total positive-relation recall (how many gold relations the user eventually sees) are both reported. A low conditional error among skipped negatives must not hide a large recall loss, for example from retrieval or from closing too much.
4. **Ambitious, evaluated targets.** §8 sets 95% retrieval recall, 85% end-to-end recall, 95% Agreed precision, 98% high-impact precision and 95% direction accuracy as objectives. §8 also assesses whether each is achievable. None is claimed today.
5. **P1 is preserved.** Model claim extraction remains an *experimental retrieval channel* running in the background. It is removed from the default path only after deterministic segmentation demonstrates sufficient quality (§4.2).
6. **Workload accounting is itemized.** Every projection separates total inference calls, expensive reasoner calls, background extraction calls and audit calls (§7).
7. **No verifier is an oracle.** A cross-family verifier lowers correlated error. It does not guarantee correctness. Its own error rate is measured, and its verdicts are treated as one more signal (§5.4).
8. **Mandatory constraints, not tradeoffs.** Source-revision binding, permission and consent generations, durable accounting, unknown-attempt no-resend, exact span validation and historical provenance are invariants. No phase may weaken them for speed.
9. **Simpler, not layered.** Every new component must replace at least as much as it adds. Each phase lists what it removes.

---

## 2. Scope of the change

| Kept (unchanged contracts) | Changed | Removed (after its phase gate) |
|---|---|---|
| Revision binding, permission generations, publish-time rechecks | Scheduling: serial → provider-aware concurrent | Universal S2 on every candidate |
| Durable reservations, request ledgers, provider audit, unknown-attempt rules | S1 role: classifier → negative filter + independent vote | Same-model P4 reading + proof as an acceptance gate |
| Exact span and revision validation | Reasoning unit: claim pair → idea pair (claims/segments as evidence) | Blocking lexical predicate-prefix and link-granularity rules |
| Seven-kind ontology and directions | Verification: same-model → evidence-validated reasoner + agreement + targeted cross-family check | Suggested / Grounded / Trusted vocabulary (migrated, §6) |
| Discovery v2 channels and bounds | Retrieval: + relation-cue channels + deterministic segments | Zero-error receipt contract for routing (replaced by §5.2 protocol) |
| Connections GUI, history, provenance | Status vocabulary (§6) | — |

---

## 3. Data flow

```mermaid
flowchart TD
  ED[idea created or edited<br/>revision r] --> SEG[deterministic segmentation<br/>sentences/clauses with byte spans]
  ED -.background, experimental.-> P1[P1 claim extraction<br/>retrieval channel + analytics]
  SEG --> EMB[embed object + segments<br/>batched]
  P1 -.-> EMB
  EMB -->|seconds| REL[Related ideas<br/>similarity only, no kind claimed]
  EMB --> RET[discovery v2.5<br/>dense + sparse + cue channels<br/>idea pairs with top segment pairs]
  RET --> S1[Drex S1 over segment/claim pairs<br/>concurrent, batched]
  S1 -->|every pair of the idea pair is a confident negative,<br/>no mandatory escalation| NEG[closed as no_relation<br/>stratified audit sample]
  S1 -->|any positive, uncertain, cue or risk signal| RS[Reasoner: one call per focus idea<br/>with its escalated partner ideas]
  RS --> NV[native validation<br/>spans, revision, roles, Policy-11 witnesses]
  NV --> AG{independent signals agree<br/>on kind and direction?}
  AG -->|yes, ordinary kind| A[Agreed]
  AG -->|yes, high-impact kind| XV[cross-family check]
  XV -->|confirms| A
  XV -->|disagrees or abstains| P[Possible, both readings shown]
  AG -->|no| P
  A --> U[user Confirm / Reject]
  P --> U
  NEG -.audit.-> AUD[different-family model<br/>+ periodic human review]
  U --> DATA[(adjudicated decisions<br/>calibration and benchmark data)]
```

---

## 4. Components

### 4.1 Scheduler (Phase 0)

- One **provider limiter** per worker, keyed by provider family. Every stage aimed at a provider (S1, S2 or reasoner, verification, audit) shares that provider's in-flight ceiling.
- **Permit before reservation:** a request is durably reserved only once a dispatch slot is held, so a reserved request is sent immediately.
- **Settlement per request,** through the existing single-writer journal. Concurrency does not change crash, cancellation or revocation semantics. Requests in flight when a stop, revocation or halting failure arrives are drained and settled. Unsettled requests left by a crash remain unknown and are never resent.
- **Progressive publication:** each candidate is verified and persisted as soon as its classification settles, and the GUI's existing polling shows it immediately. Outcome bookkeeping stays in deterministic candidate order.
- Phase 0b extends this across jobs (P1 prefetch in budgeted steps, then multi-lease). §ROADMAP explains why that is the next latency floor.

### 4.2 Segmentation and P1 (Phase 1–2)

- **Segmenter (native, deterministic):** sentence and clause spans with byte offsets, language tag and stable hashes. It needs no model and has no failure modes besides malformed text. It is the default retrieval granularity once qualified.
- **P1 (preserved, experimental):** runs in the background with the same contracts as today. Its claims feed a separate retrieval channel and analytics. It is not on the critical path for first results.
- **Retirement gate for P1 as a default channel:** on the benchmark, segment-only retrieval must reach ≥ P1 retrieval recall@budget − 1 point, overall and for each of EN, BG and EN↔BG, with no relation kind losing more than 3 points. Until then both channels run, and fusion takes the union under the same per-object budget.

### 4.3 Discovery v2.5

- Discovery v2 channels unchanged: dense, BM25, RRF, a dense-only cross-language quota, object→claim expansion and adaptive budgets.
- **Relation-cue channels** (bilingual lexicons; a cue only promotes a pair into candidates and forces escalation, it never counts as evidence):
  - replacement and negation (supersedes, contradicts);
  - requirement (depends_on);
  - measurement and test markers paired with policy-like targets (supports, derived_from).
- Bounded: `MAX_CANDIDATES` per source is unchanged. Do not raise K to buy recall.
- **Actor/action/scope index (Phase 3):** built lazily from reasoner outputs, never from a separate extraction call.

### 4.4 S1 — Drex Max v1.1

- **Role:** a cheap negative filter and an independent vote on kind and direction.
- **It never accepts a positive alone.** Drex supplies no citations.
- The confident-negative gate (§5.2) is the only path by which S1 decides anything without another model.

### 4.5 Reasoner (Phase 1)

- Replaces S2 + P4 reading + P4 proof (three Muse calls) with **one call per focus idea**, covering its escalated partner ideas. Each source text is sent once per call.
- **Output per proposed relation:**
  - kind and direction;
  - exact quotes from both sources;
  - scope and conditions;
  - the strongest rival kind and why it loses;
  - self-reported confidence;
  - `no_relation` or abstention where appropriate.
- **Model:** Muse initially (provider-neutral contract). Any stronger model can replace it behind the same operation version.

### 4.6 Native validation (Phase 1) — about six rules

| Rule | Why it stays |
|---|---|
| Quotes are exact spans of the current revisions | Prevents fabricated evidence. Cheap and deterministic. |
| Revision, membership and permission still current at publish | Correctness and privacy invariants |
| Distinct objects, valid direction for the kind | Structural ontology contract |
| `contradicts`: both endpoints cite the same action or obligation with overlapping scope (Policy 11 witness) | Blocked all three historical false contradictions |
| `supersedes`: the replaced endpoint cites a governing rule, not a historical observation (Policy 11 witness) | Blocked both historical false supersessions |
| Cue/prerequisite lexicon forces escalation | Cheap guard against confident S1 misses |

**Demoted to explanation metadata (no longer blocking):** token-prefix predicate equality for `extends` (fails valid EN↔BG translations), observation-vs-rationale link granularity (both are `supports`), and modality equality to P1 projections (inherits extraction errors). The multilingual effect of the Policy 11 lexical action alignment is measured in Phase 1. If it costs recall on BG or EN↔BG, it moves from lexical matching to the reasoner's cited action quotes.

### 4.7 Cross-family verifier (Phase 2)

- Applies to every `contradicts`, `supersedes` and `depends_on` proposal before it can be Agreed, and to disagreements the user opens.
- Implemented with a different provider family, or a local NLI model for `contradicts` and `duplicates` only.
- **It is a signal with its own measured error.** Its precision and recall are reported per kind on the benchmark. A verifier agreement can raise a proposal from Possible to Agreed. A verifier disagreement never deletes a proposal. It keeps it Possible, with both readings shown.

### 4.8 Audit

- Closed negatives are sampled deterministically by stratum: routine 5%; mixed-language, near-threshold and single-channel 20%.
- **Phase 0:** sampled negatives also go to S2, as diagnostic comparison data.
- **Phase 2:** sampled negatives go to a different-family model. A human reviews a monthly slice.
- Horvitz–Thompson estimates of missed relations are published with intervals. They estimate *model-adjudicated* misses until human review confirms them.

---

## 5. Routing

### 5.1 Phase 0 diagnostic selective-negative routing (implemented)

Version `cg25.selective-negative.diagnostic.1.app-muse`. It is selected only by the per-project owner flag `cg25.selective_negative_diagnostic`, for the Muse composition.

| Condition | Route |
|---|---|
| Drex `no_relation` with `p(no_relation) ≥ 0.90`, and no mandatory escalation | Close without S2. Deterministic audit sample. |
| Drex positive | S2 (MissingEvidence), never bypassed |
| `p(no_relation) < 0.90`, missing scores, abstention | S2 (LowConfidence) |
| Competing kinds, Drex uncertainty markers, untrusted source | S2 |
| Anchored prerequisite signal or prior dependency | S2 (ExplicitPrerequisite) |
| Bilingual cue word in either claim | S2 (HighConsequence) |
| Closed negative drawn by the audit sample | S2 (NegativeAudit), recorded as a diagnostic comparison |

- The production `cg2.drex.confidence-first.1` path is unchanged. Without a qualified receipt it still escalates every candidate (regression-tested).
- Closed negatives remain labeled as S1-closed and unaudited in provenance. They never become independent truth.

### 5.2 Production negative gate (Phase 2) — replaces the zero-error receipt

- **Loss:** a gold relation (any kind) inside an idea pair that the gate closed.
- **Method:** Learn-then-Test over a threshold grid τ ∈ {0.80, 0.85, 0.90, 0.95, 0.97}. Fit chooses τ. Validation certifies it. Held-out test reports it.
- **Gate A — conditional risk:** missed-relation rate among closed idea pairs ≤ 3% at δ = 0.10, separately for EN, BG and EN↔BG.
- **Gate B — recall cost:** the gate's absolute loss of end-to-end gold-relation recall ≤ 2 points overall and ≤ 3 points for every kind and language group, compared with the same pipeline running the reasoner on every candidate idea pair. This is the owner's requirement that conditional risk must not hide recall loss.
- Both gates must pass. If B fails while A passes, τ rises until B passes. If no τ passes, the gate stays diagnostic.

### 5.3 Escalation to the reasoner (Phase 1)

An idea pair goes to the reasoner if *any* of its segment pairs is a Drex positive, is below τ, carries a cue or risk signal, or was drawn by the audit sample.

### 5.4 Agreement

A reasoner positive is **Agreed** only if all of the following hold:

- native validation passes;
- the Drex top positive matches kind and direction, or falls in a benchmark-qualified benign confusion pair, e.g. supports↔derived_from (qualification requires ≥ 95% precision of the pair on the benchmark);
- for a high-impact kind, the cross-family check also agrees.

Otherwise it is **Possible**. Agreement statistics are reported per kind, with the precision of Agreed and of Possible measured separately. A Possible relation is not presumed wrong.

---

## 6. User-facing semantics

| Tier | Shown as | Meaning (exact UI wording guidance) |
|---|---|---|
| Related | sidebar "Related ideas" | "Similar topics. No relationship type identified." |
| Possible | dimmed edge with its kind name | "One reading suggests *<kind>*. Not independently confirmed." Both readings are shown when they differ. |
| Agreed | normal edge with its kind name | "Independent analyses agree on *<kind>*, with matching evidence. Review recommended." Never "verified" or "true". |
| Confirmed | solid edge | "You confirmed this relationship." |
| Rejected | hidden, restorable | "You rejected this relationship." |

- All seven kinds keep distinct labels, icons and direction arrows.
- **Migration:**
  - historical Grounded and Suggested become Possible, with provenance *"CGv2 diagnostic, same-model check"*;
  - nothing becomes Agreed retroactively;
  - historical records are never rewritten — the tier is a projection over immutable history.

---

## 7. Workload model (40 ideas; itemized per principle 6)

**Basis [measured]:** 1,289 claim pairs, 348 idea pairs, 117 claim pairs in 34 idea pairs with a Drex positive or `p(no_relation) < 0.80`. At τ = 0.90 more pairs escalate (~ +25% claim pairs [E]).

| Call class | CGv2 historical [M] | Phase 0 (concurrency + diagnostic selective, current S2 architecture) [E] | CGv2.5 Phase 1–2 [E] |
|---|---:|---:|---:|
| Background extraction (P1) | 40 | 40 | 40 (experimental channel) |
| Embedding requests | 40 | 40 | ~40 |
| S1 Drex requests | ~544 (333 + 211) | ~430 | ~430 |
| **Expensive reasoner / S2 calls** | **1,289** | **~290** (22% retained in clean-room replay) | **~35–60** |
| P4 / verification calls | 136 (58 + 78) | ~60–130 (unchanged path) | ~10–20 cross-family |
| Audit calls (closed negatives) | 0 separate (all S2) | inside S2 count | ~25–50 (different family) |
| **Total inference calls** | **~2,050** | **~900–1,000** | **~580–640** |

Scaling is linear per idea for bounded per-idea discovery (audit §G2). Per new idea in steady state: ~11 Drex requests, ≤ 1 reasoner call, ≤ 1 verifier call, ~1 audit call per 10 ideas, plus 1 background P1 call.

---

## 8. Quality objectives and feasibility

**Measurement unit:** a gold relation is (idea pair, kind, direction) labeled by two independent reviewers with adjudication on the held-out benchmark.

| Objective | Definition | Evidence today | Feasibility assessment | Sample needed to *demonstrate* (one-sided 95% Wilson LB ≥ target) |
|---|---|---|---|---|
| **95% retrieval recall** | Gold idea pairs present among discovery candidates within budget | 13/14 provisional references after discovery v2 (LB 73%) | **Plausible** with cue channels + segments. Contradiction and dependency recall is the risk. | ~180 gold pairs if true recall 97.5% |
| **85% end-to-end recall** | Gold relations shown as Possible ∪ Agreed with correct kind and direction | Unmeasured. Provisional references suggest roughly half to two-thirds. | **Ambitious.** Needs retrieval ≥ 95% and reasoner kind+direction ≥ 90%. Likely a Phase 3 outcome, not Phase 1. | ~370 gold relations if true 88% |
| **95% Agreed precision** | Agreed relations correct in kind and direction | 6/6 historical agreement cases defensible (LB 69%) | **Plausible but unproven.** Agreement filters well. Small n. | ~280 Agreed relations if true 97% |
| **98% high-impact precision** | Agreed contradicts/supersedes/depends_on correct | Historical: all 5 high-impact Grounded from S2-only promotions were wrong | **Very ambitious.** Achievable only with low coverage (more remain Possible). Must be reported with coverage. | ~450 high-impact Agreed relations if true 99% — larger than any foreseeable corpus |
| **95% direction accuracy** | Correct direction on correct-kind directional relations | Drex 68% (Phase 2A). Muse better on reviewed cases. | **Plausible on Agreed**, where agreement filters reversals. Unlikely on Possible. | ~180 directional relations if true 97.5% |

**Gate policy:**

- **Phase 1** gates on point estimates within 3 points of target, with intervals reported.
- **Phase 3** gates on lower bounds.
- High-impact precision is gated as "point estimate ≥ 98% with coverage reported". The LB form is infeasible at realistic corpus sizes, and the specification says so instead of pretending otherwise.

**Always reported alongside:**

- skipped-negative risk (§5.2 A) and recall cost (§5.2 B);
- per-kind precision and recall;
- macro-F1 and ECE for any displayed score;
- escalation rate;
- reasoner calls per idea;
- cost per correct relation;
- time to first relation;
- end-to-end latency.

---

## 9. Failure modes and responses

| Failure | Detection | Response |
|---|---|---|
| Drex confident on a true relation | audit stratum recovery, Gate A/B | raise τ, add cue terms, widen audit stratum |
| Reasoner fabricates a relation with valid quotes | Drex disagreement → Possible. Cross-family for high-impact. Benchmark precision of Possible. | prompt/model change under a new version |
| Correlated error between Drex and the reasoner | benchmark precision of Agreed per kind | demote that kind to require cross-family agreement |
| Verifier error | per-kind verifier precision/recall | verifier is a signal only (§4.7) |
| Provider quota under concurrency | 429/quota outcomes, visible "throttled" state | lower that provider's ceiling. Adaptive backoff (Phase 0b). |
| Crash mid-flight | unsettled ledger rows | unknown attempt, never resent (unchanged) |

---

## 10. Storage and API

- **Phase 0:** no schema change. New policy version string; additive optional per-project flag `cg25` in `graph-diagnostic-config.json`.
- **Phase 1** (additive migration):
  - `cg2_claim_relations.payload` gains `tier`, `votes[]` (model, kind, direction, confidence, operation version) and `verifier_family`;
  - a new `cg25_segments` table (object, revision, span, hash, language);
  - existing rows project to Possible.
- **API:** `cg2_graph` returns `tier` and `votes`. `cg2_processing` adds `published_relations` and `first_relation_at`.
- **Rollback:** each phase is flag-gated, and new operations are versioned. Disabling a flag restores the previous path without data loss.
