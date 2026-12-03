# CGv2.5 Core Implementation: final report

Branch `codex/cg25-phase1`. Commits: Phase 1a `42add24`, Phase 1b `b3f392b`, Phases 1c and 1d in the commit that adds this file. Nothing was pushed, merged or released. No live inference was sent during Phase 1. The legacy clean-room run was not resumed.

Every CGv2.5 behaviour is behind per-project owner flags (`graph-diagnostic-config.json` → `cg25`):
- `scoped_discovery` and `streaming` (1a)
- `native_segments` (1b)
- `reasoner` (1c/1d)

With all flags off the app runs the historical CGv2 pipeline unchanged. That is the rollback and the A/B baseline.

## 1. Architecture

```mermaid
flowchart LR
  E[Edit / new idea] --> SEG[Native segmentation<br/>cg25.segments.1, &lt;1 ms]
  SEG --> EMB[OpenAI embeddings<br/>object + changed segments only]
  EMB --> REL[Related tier<br/>object-vector neighbors, no AI]
  EMB --> DISC[Scoped discovery<br/>affected neighborhood + bounded reconciliation]
  DISC --> S1[Drex S1<br/>fast negative filter + independent vote]
  S1 -- gate closed --> NEG[(claim pair closed)]
  S1 -- escalated idea pairs --> OWN[Idea-pair ownership<br/>cg25_idea_pairs]
  OWN --> RSN[Unified reasoner<br/>focus + ≤4 partners, exact quotes]
  RSN --> VAL[Native validation<br/>citations, revisions, permissions, safeguards]
  VAL --> TIER{Agreement}
  S1 -. votes on cited propositions .-> TIER
  VER[Independent verifier<br/>interface, none by default] -. high-impact .-> TIER
  TIER --> OUT[(cg25_relations<br/>Possible / Agreed / Confirmed<br/>+ immutable history)]
```

## 2. Component inventory: before and after

| Component | CGv2 (Phase 0c) | CGv2.5 (flags on) |
|---|---|---|
| Claim extraction | P1 Muse, 1 request per revision, p50 12.4 s, mandatory | Native segmentation, deterministic, no provider. P1 remains an optional channel (flag off). |
| Embeddings | Object + P1 claims, re-embedded per revision | Object + segments. Unchanged segment text reuses its vector. |
| Discovery | Project-wide frontier: about 38–39 delta jobs per edit | Affected neighborhood (previous, newly relevant, late, removed partners), capped at 16 with bounded reconciliation |
| S1 | Drex on every claim pair, feeding S2 | Drex on every claim pair, as filter + independent vote |
| S2 | Muse on every escalated claim pair (397 requests in run 3) | **Removed** in reasoner mode |
| P4 reading + proof | Muse, 141 requests in run 3 | **Removed.** The reasoner gives evidence; native validation checks it. |
| Same-model "verification" | P4 Muse confirmed Muse S2 (5/13 Grounded were wrong) | None. Agreement needs Drex. High-impact kinds need an independent verifier. |
| Within-job barrier | S2 waited for every S1 batch | Streaming S1→S2 (legacy mode). Reasoner after the job's S1 lane. |
| Pair ownership | Claim-pair ownership + shared-pair waits | Plus idea-pair ownership per revision pair |
| Publication | `cg2_claim_relations` (verified / suggested / …) | `cg25_relations` tiers + history. The CGv2 table is untouched. |
| GUI data | `cg2_graph` | `cg25_graph` (Related + tiers, seven kinds, disagreement). Front-end rendering is pending. |

## 3. Mandatory AI operations removed

- **Per source revision:** P1 extraction (1 Muse request).
- **Per escalated claim pair:** S2 (1 Muse request), P4 reading and P4 proof (1 Muse request per verified candidate).
- **Per escalated idea pair:** now *shared*. A single reasoner request serves up to 4 partners of one focus.
- **Per edit:** project-wide rediscovery is gone. An unrelated edit queues 0 other sources (fixture: 11 → 0).

## 4. Database and migrations

Schema 20 (`storage/cg2_v20.sql`) is additive. No CGv2 table, row or trigger changes.

| Table | Purpose |
|---|---|
| `cg25_reconcile` | Bounded reconciliation request when an affected neighborhood overflows |
| `cg25_idea_pairs` | Revision-pair ownership: claimed, resolved or failed |
| `cg25_reasoner_requests` | Durable ledger: in_flight, finished or uncertain, with permission generation, reservation, accounting and response |
| `cg25_relations` | Tiered, revision-bound relations |
| `cg25_relation_history` | Immutable history (no UPDATE or DELETE triggers) |

The Phase 1a scoped plan is stored in the existing evolution plan JSON (`discovery.scoped`) and needs no schema change. Native segment projections reuse `cg2_claim_projections` with extractor `cg25.segments.1`, so historical P1 projections stay intact. Pre-migration backups follow the Phase 0c procedure: verified copies, credentials excluded, `integrity_check`.

## 5. Retrieval comparison

Full results are in [PHASE1B.md](PHASE1B.md). Summary: object vectors alone reach 100% recall at 8 on 26 reference pairs (23 of them cross-language). P1 claim vectors add nothing at idea level. Lexical segment matching hurts bilingual recall, so it is used only as an admission gate. Native segments contain every P1 anchor and all 90 historical evidence quotes.

## 6. Offline semantic regression results

| Requirement | Result | Where |
|---|---|---|
| Previously missed bilingual relations | Cross-language references: 100% recall at 8 from object vectors. A bilingual duplicate is accepted with exact Cyrillic spans. | PHASE1B; `reasoner::bilingual_duplicate…` |
| 5 incorrect Grounded acceptances | All 5, and both disputed, stay Possible (`drex_disagrees`). 5 of 6 defensible reach Agreed; G12 waits for the verifier. | `tiers::historical_grounded_cases…` |
| False contradictions on distinct actions | Rejected (`contradiction_distinct_action`), as are disjoint scope and conflicting conditions | `reasoner::false_contradiction…` |
| Wrong supersession endpoints | Endpoints follow the stated direction. Symmetric supersession is rejected. The same referent is required. | `reasoner::supersession…` |
| Multiple relations per idea pair | Up to 3, de-duplicated. Inconsistent sets are rejected. | `reasoner::multiple_relations…` |
| Newly relevant neighbors after edits | Matches project-wide rediscovery | `phase0b::an_edit_that_makes_a_neighbor_newly_relevant…` |
| Context invalidation | The old-revision relation goes stale. Reasoner relations go stale with history. | `phase0b::a_context_change…`, `…edit_rebinds_revisions` |
| Concurrent pair ownership | 4 concurrent jobs: each idea revision pair dispatched at most once | `phase0b::reasoner_mode…` |
| Cancel, revoke, crash, recovery | Pre-dispatch stop or revoke releases pairs. Unknown attempt → uncertain, never resent. Startup converts in-flight to uncertain. Cancel and resume never repeat. | `phase0b::an_unknown…`, `…cancelling_reasoner…`, legacy crash tests |
| Exact accounting | Reasoner accounting is stored per request. The Luna bounded path meters each step. Legacy per-step meter tests pass. | ledger + `phase0b::pipelined…` |
| Segmentation fidelity | EN and BG, conditions, bullets, multibyte, determinism, cap | `segments::tests` |
| Agreement and disagreement publication | Agreed, Confirmed, held-by reasons and disagreement lists | `tiers::tests`, `phase0b::drex_agreement…` |
| No repeated successful dispatch | Asserted in every reasoner end-to-end test | `no_repeated_reasoner_dispatch` |

**Full native suite:** 1,542 passed and 8 failed. All 8 failures pre-date this work and are in files this work did not touch: the `runtime::tests` schema-17 tripwires and the `native_security::pairing_qr` crypto tests. One pipelined timing test flaked once under full-suite load and passed 3 of 3 alone.

## 7. Performance projections (40-idea cold run, run-3 corpus)

These are **projections, not measurements.**

Assumptions:
- Phase 0c measured rates: OpenCode 8 concurrent, about 3 req/s; Drex 3 concurrent at 110 RPM, 1.84 req/s, p50 1.55 s; OpenAI p50 0.3 s.
- Scoped discovery nominates the same 352 idea pairs.
- Claim pairs scale with segments² against claims²: 82/110 gives about 0.56×.
- The 169 idea pairs that reached S2 in run 3 reach the reasoner.
- A reasoner request takes 10–20 s (S2 was 5.4 s per claim pair, P4 8.5 s).

| Step | Run 3 measured | CGv2.5 projected |
|---|---|---|
| P1 | 40 req, 524 busy-s, gates everything | 0 |
| Embeddings | 40 req | 40 req (object + segments per object) |
| Drex S1 | 611 req (2.39 pairs/req) | ~340 req at the current batch size; ~140 at 6 pairs/req |
| Muse S2 + P4 | 397 + 141 = 538 req | ~45–70 reasoner req (169 idea pairs, ≤4 per request, ownership-split) |
| Total requests | 1,229 | ~425–450 (current Drex batching); ~225–250 (Drex batch 6) |
| Muse tokens | 1.37 M (in + out) | ~0.3–0.5 M (each request carries ≤5 ideas × ≤24 segments) |
| Related ideas ready | after P1 + index (≥ 13 s) | ~0.3–1 s after indexing (no AI) |
| First typed relation | 88.4 s | ~15–25 s (index + Drex + one reasoner request). The 5–15 s target needs the reasoner p50 at or under 10 s. |
| Cold completion | 724 s | **Drex-bound:** ~185–200 s at the current batch size (just above the 3-min target); ~90–130 s at Drex batch 6 (meets 1–3 min) |
| Unrelated edit | 38–39 delta jobs, 127 s p50 | 0 rediscovery; ~1 embed req, ~5–10 Drex, 1–2 reasoner; ~20–30 s |

The main risk to the targets is Drex throughput (120 RPM account limit, not raised), not Muse.

## 8. Estimated requests by provider (40-idea cold run)

| Provider | Run 3 | Projected | Change |
|---|---|---|---|
| OpenCode Go (Muse) | 578 (P1 40, S2 397, P4 141) | 45–70 | −88% to −92% |
| Drex | 611 | 140–340 | −44% to −77% |
| OpenAI embeddings | 40 | 40 (fewer re-embeds on edits) | 0 cold; −50%+ per edit |
| Independent verifier | 0 | 0 by default. With one: ≤ the number of Drex-agreed proposals (~10–25). | interface only |

## 9. Final real-provider qualification plan

This is one scoped campaign. It needs **explicit owner authorization** before it runs.

1. **Preparation (offline).** Fresh isolated profile with the run-3 40-idea corpus. Verified backups. Flags: `pipelined`, `scoped_discovery`, `native_segments`, `reasoner`. No verifier.
2. **Embedding pass.** About 122 texts. Records segment-vector recall at the proposition level (the segment-vector part of the A/B/C comparison).
3. **Drex batch probe.** Find the largest accepted in-run batch at 110 RPM. Choose the batch size that meets the 1–3 min target without 429s.
4. **Cold run.** Measure:
   - wall time, first Related, first Possible, first Agreed
   - requests and tokens per provider
   - duplicate dispatch, unknown attempts
   - reasoner validation and safeguard rejection rates
5. **Semantic replay.** Run the reasoner on the 34 reference cases and the 13 historical Grounded pairs. Report exact kind and direction, Possible / Agreed / Confirmed by reference status, and negative-control leakage. Compare against the run-3 legacy outcomes.
6. **Edits.** 10 single-idea edit cycles. Measure related-ready, first relation, completion, and rediscovery count. Check stale handling.
7. **Safety.** Cancel mid-reasoner, kill the process mid-reasoner, then restart (uncertain, never resent). Revoke the permission mid-run.
8. **A/B.** Repeat steps 4–5 with all flags off (legacy) on an identical fresh profile, for a same-day baseline.

Spend estimate, from the run-3 rates: well under the Phase 0c run cost (run 3 reported $0.27). No higher quotas are assumed.

## 10. Remaining semantic qualification requirements

- Live reasoner reading quality: kind, direction, exact quotes and abstention on the reference set. All Phase 1 evidence for the reasoner is contract-level only.
- Choice and qualification of an independent high-impact verifier (another model family). Without it, contradicts, supersedes and depends_on stop at Possible.
- Drex vote coverage. Agreement needs Drex to have labelled a *cited* proposition pair. Measure how often reasoner citations fall outside Drex-scored pairs (`no_independent_signal`).
- Segment-vector proposition selection (needs the embedding pass).
- Human adjudication of the reference set. It is still single-assistant review, not gold.
- GUI rendering of `cg25_graph` tiers, disagreement and the seven kinds, with screenshots.
- The production negative bypass stays disabled until the qualification shows gate-closed pairs carry no source-supported relations.
