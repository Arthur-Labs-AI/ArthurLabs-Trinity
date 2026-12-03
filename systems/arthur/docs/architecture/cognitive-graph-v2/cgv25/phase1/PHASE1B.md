# CGv2.5 Phase 1b: native segmentation (acceptance report)

Branch `codex/cg25-phase1`. Offline only: native tests, the retained Phase 0c run‑3 database (read‑only), and saved reference cases. No inference was sent.

## What changed

| Area | Change |
|---|---|
| `graph_v2/segments.rs` (new) | `SegmentExtractor` (`cg25.segments.1`). Deterministic sentence and bullet segmentation of the body. Exact UTF‑8 spans, the title as context, condition spans (EN and BG), polarity and modality cues. No provider. |
| Clause policy | Segments are never split at commas or semicolons, so a compound condition ("only if A, unless B") stays in one segment and is also exposed as typed condition spans. |
| Identity | Segments go through the existing projection path, so claim IDs stay revision‑bound (`cg2:sha256(fingerprint, index, claim)`). The extraction still validates against `Extraction::validate`. |
| `storage/graph_v2_index.rs` | `same_text` reuse. When an edit gives an unchanged sentence a new revision‑bound ID, its vector is reused. Reuse needs the same object, embedding space, template, dimensions, generation and input hash. The embedding identity stays locked. |
| `commands/graph_v2.rs` | Owner flag `cg25.native_segments`. When it is on, the pipeline extractor is `SegmentExtractor` and the schedule has no P1 provider slot. When it is off, the historical P1 path is unchanged. This keeps rollback and A/B. |
| P1 | Kept as an optional experimental channel behind the flag. It is not retired. |

## Mandatory AI operations removed

With `native_segments`, the critical path no longer includes generative P1 extraction (one Muse request per source revision, about 10–30 s each in Phase 0c). Segmentation takes under 1 ms per idea. Related ideas depend only on object vectors and segment vectors. There is no generative step.

## Tests (all pass)

- `graph_v2::segments::tests` (6): EN spans, modality and title context. BG spans, prohibition, negation, `само ако` / `освен ако`. A compound condition stays in one segment. Bullets, enumerators and title‑only ideas. Determinism and the 256 cap (marked Partial, never silently truncated). Multibyte and emoji spans.
- `phase0b::native_segments_publish_the_same_graph_without_any_generative_extraction`: 12‑idea bilingual fixture. Zero P1 calls (the legacy path makes 12). The published graph is identical to the P1 fixture graph. No duplicate dispatch. 12 `cg25.segments.1` projections.
- `phase0b::an_edit_re_embeds_only_changed_segments`: adding a sentence re‑embeds exactly 2 texts, the object document and the new sentence. The unchanged sentence keeps its vector across the revision.

## Offline retrieval comparison (idea‑pair level)

Tool: `tools/phase1b_retrieval.py`. Output: `phase1b-retrieval.json`. Segments: `r3-native-segments.json`.
Data: the run‑3 profile (40 ideas, 110 stored P1 claims and vectors, 40 object vectors), plus 34 retained reference cases (26 positive, 23 of them cross‑language EN↔BG; 8 negative controls). The references come from a single‑assistant review, not human gold.
Metric: for each reference idea pair, the best rank of one idea in the other's candidate list.

| Variant | R@2 | R@4 | R@8 | R@16 | Cross‑lang R@8 | Mean rank | Neg. controls ≤8 |
|---|---|---|---|---|---|---|---|
| Object vectors only | 0.42 | 0.69 | **1.00** | 1.00 | **1.00** | **3.15** | 6/8 |
| P1 claim vectors only | 0.38 | 0.54 | 0.85 | 1.00 | 0.83 | 4.50 | 6/8 |
| A: P1 claims + object (RRF) | 0.35 | 0.58 | 1.00 | 1.00 | 1.00 | 3.65 | 6/8 |
| B: segment lexical + object (RRF) | 0.27 | 0.27 | 0.69 | 1.00 | 0.65 | 7.15 | 5/8 |
| C: hybrid (RRF) | 0.12 | 0.19 | 0.65 | 1.00 | 0.61 | 6.27 | 6/8 |

Findings:
1. **Idea‑pair candidate selection does not need P1.** Object vectors alone reach 100% recall at 8 on this set, including every cross‑language pair. P1 claim vectors do not improve idea‑level recall: they are worse alone and dilute the early ranks when fused.
2. **Lexical segment matching must not drive ranking.** It cannot match EN↔BG and degrades bilingual recall. Phase 1a scoped discovery uses lexical overlap only as an *admission* OR‑gate for newly relevant neighbors, which is unaffected. It never ranks with it.
3. The candidate cap of 16 (`AFFECTED_CAP`) holds 100% of references in every variant.
4. Negative controls rank inside the top 8 in 6 of 8 cases for every vector variant. Retrieval cannot provide precision. Drex (fast negative filter) and the Phase 1c reasoner remain responsible for it.
5. **Not measured offline:** native *segment vectors* need one embedding pass (about 82 texts for this project, well under $0.001 at the recorded rate). That pass is part of the single Phase 1 qualification campaign. Segment vectors are used *inside* an escalated idea pair, to choose the at most 2 proposition pairs per relation candidate. They are not used for idea selection.

Production design that follows: object vectors select idea pairs. Segment vectors pick propositions within a pair. P1 claims become an optional, offline‑evaluated channel.

## Citation fidelity

- Every one of the 110 stored P1 body anchors lies inside exactly one native segment. Segments are never finer than P1 propositions.
- All 90 historical evidence quotes from the reference relations are covered: 64 are inside one segment's text, and 26 are title quotes covered by the segment's title context.
- Native segments are therefore valid exact‑citation units for the Phase 1c reasoner.

## Known limits

- Cue‑based polarity and modality are hints only. They never assert a relation. The reasoner reads the text.
- A sentence holding two independent propositions stays one segment. The reasoner selects the proposition inside it by exact quotation (Phase 1c), so splitting is not needed for citation.
- The extraction step still returns `Deferred` after publishing, so one extra job claim is made per source. It costs no provider request, and wall time is unaffected outside fixtures.
