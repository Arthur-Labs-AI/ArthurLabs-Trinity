# CGv2.5 reasoner semantic remediation: offline analysis

Sources:
- the run-2 qualification profile, read-only
- `reconstructed-cycle2-cycle4.json`, produced by `reconstruct.py` from the stored request rows, idea revisions, native segment projections and escalated claim pairs
- `d6-breakdown.json`, produced by `d6.py`

**Limitation:** CGv2.5 run 2 stored only the *validated* outcome, not the model's raw answer. The model's own competing-interpretation text survives inside the stored proposals, but rejected or unparsed content does not. Contract v2 now stores the decoded model answer with every request (`response.wire`).

## D9: context sensitivity (edit cycle 4)

The supersession came from request `16607a8e`: focus #19 (draft revision `12e86f62`), batched with 4 partners, 2,918 input and 1,157 output tokens.

| Candidate origin | Finding |
|---|---|
| Input construction | **Correct.** All four focus segments were sent, in order. |
| Context visibility | **Visible.** Segment 0 "Чернова за обсъждане, която още не е одобрена" ("a discussion draft, not yet approved") and segment 3 "Докато черновата не бъде приета, августовският маршрут остава в сила" ("until the draft is adopted, the August route remains in force") were in the input. |
| Prompt instructions | **Root cause.** v1 defines supersedes as "the source explicitly replaces or retires the target". That paraphrase drops Ontology v2's "for the relevant scope, including any effective time or trigger". Nothing asks the model to judge whether a proposition is adopted, proposed, hypothetical or in force. |
| Relation ontology | Adequate. Ontology v2 requires explicit displacement *including effective time or trigger*. |
| Structured output contract | **Contributing.** There is no field for an endpoint's semantic status. The model answered `conditions: compatible`, although "until the draft is adopted" is the governing condition. Its competing reading ("focus explicitly retires it") shows it reasoned from the replacement verb alone. |
| Partner batching | Possible contributor, untested. This was a maximal batch (4 partners) with the longest output. Measured in the campaign. |
| Model reasoning | It followed the literal replacement verb and the v1 definition. Drex also voted supersedes on the same sentence pair (Drex only sees claim-level context). |

**Remedy (contract v2, `cg25.reasoner.2`):**
- Each side of each relation carries its semantic status read from the complete source: force, type and time.
- The prompt states that sentences elsewhere can make a quoted sentence proposed, draft, hypothetical, historical, conditional or reported.
- Supersedes and contradicts are restated from Ontology v2, including "in force" and effective conditions.
- Native validation requires the declared status to be compatible with the kind (`status_compatible`):
  - A supersession source must be in force, and its target must be a governing rule.
  - A contradiction needs two commitments in force, of the same proposition type and not historical against current.
  - A duplicate needs the same type and force.
  - An extension needs the same type.
  - A support source must be evidence or rationale.
  - derived_from needs a decision or inference as source and a premise as target.
  - A depends_on source must not be rejected or hypothetical.
- These rules work on the model's own reading of the complete source. **There is no keyword rule, and a draft can still support, extend, duplicate or depend.**

## D10: missed relation (edit cycle 2)

Request `8b32a5eb`: focus #40 (edited), partners User-facing notice, Read-only reviewer and Redacted traces (#23); 2,748 input and 580 output tokens.

- **The input reached the reasoner complete.** #40's new sentence (segment 2) and all three #23 segments were present. The look-first hints pointed exactly at #40 segment 2 against #23 segments 1 and 0. Drex voted no_relation on both hinted pairs.
- **Ontology fit.** #40's sentence ("release notifications … carry only the run identifier, stage name and failure category") and #23 ("support staff need run identifiers, stage names … they do not need source text or secrets in trace events") are *parallel applications of one redaction principle to different artifacts*:
  - **duplicates** fails: the subject and scope differ.
  - **extends** fails: the source does not refine the same proposition.
  - **supports** fails: neither is evidence for the other.
  - **depends_on** fails: neither is a prerequisite.
- The pair **is shown as Related** (embedding similarity 0.379, the third nearest).
- **Root cause:** the predefined expectation in `edit-plan.json` (written by me before the run) asked for a typed relation that Ontology v2 does not define. "Unrelated" is ontology-consistent. **Owner decision:** keep parallel policies at Related, or add a kind in a future ontology version (out of scope; no ontology change made).
- The campaign still compares batched against single-pair reasoning on this exact pair (EC2 and group `cycle2`). Held-out cases test recall where a typed relation does hold: implicit dependency, cross-language paraphrase and BG supports.

## Systematic ontology confusion (run 2)

| Cases | Reasoner | Reference | Assessment against Ontology v2 |
|---|---|---|---|
| R12, R23–R25 (#28 ← #27) | derived_from | extends / supports | **Legitimate alternative, leaning reasoner-correct.** #28 says "*Because* the clean-checkout experiment revealed local-only passes, the first review template should ask …". That is a decision formed from a finding, the ontology's own derived_from pattern. **Owner adjudication.** |
| R13, R21, R22 (#34 ↔ #33) | duplicates | supports | **Genuine error.** #34 is an observation (a test restart preserved the attempt ID); #33 is a governing rule. Duplicates requires equivalent modality. v2's status check rejects observation-versus-rule duplicates. |
| R17 (#3 → #32) | supports | depends_on | **Unresolved.** #32 is a failure-handling rule that waits for ledger recovery, not a stated prerequisite of #3's handoff. Both labels are weak. **Owner adjudication.** |
| R20 (#19 → #17) | extends | depends_on | **Likely error.** #19's "cloud model … only after confirmation" needs #17's confirmation step; "only after" marks necessity, so depends_on fits. v2 sharpens the boundary ("cannot be carried out … without"). |
| R19 (#21 ↔ #22) | duplicates (Agreed) | extends | **Legitimate alternative.** Both require checking ownership and permission before using a cached reference, and each adds a different detail (cached results; moved files). **Owner adjudication.** |
| R18 (#6, #7) | extends with reversed direction | extends #6 → #7 | Direction dispute on near-equivalent provenance rules. **Owner adjudication.** |

v2's decision boundaries cover each confusion: based on → derived_from; same event or rule with different detail → extends unless fully equivalent; an observation of a rule supports it; helpful is not necessary.

## Historical false Grounded (exact endpoints)

| Case | Historical endpoints | Run-2 relation | Classification |
|---|---|---|---|
| G10, G13 | The old rule was represented by its *effects* ("uniform baseline", "cost as much to initiate") | Cites the actual routing rule "The August design sent every code review through the larger cloud model", the same endpoint as defensible G12 and R14 | **Corrected relationship between valid propositions** in the cold run. Incorrect in the draft context (D9). |
| G07 | "Queue a new capture" selected as the action | "must open a saved workspace … without internet" against "must not open … until online check, even if cached", same profile | **Different, valid propositions; genuinely unresolved.** The reference R16 asks for owner adjudication. |
| G08, G09 | Scope sentences as propositions | Same as G07, with scope sentences only as context | Not the historical error. Same open question (R16). |

Staying at Possible is not counted as a correction in either direction.

## D6: proposition-level agreement (37 cold-run relations)

| Category | Count |
|---|---|
| Drex agrees on a cited pair | 9 |
| Drex no_relation on a cited pair (actual disagreement) | 23 (12 supports, 9 extends, 2 duplicates) |
| Drex another kind on a cited pair | 5 |
| Direction disagreement | 0 |
| Different endpoints | 0 |
| Missing coverage (no vote) | 0 |
| Multi-segment citation (granularity) | 20 of 37 (14 of the 28 disagreements) |

The reasoner almost always cites the hinted (Drex-scored) pairs, so **targeted blind Drex would have added 0 votes in run 2**. The gap is semantic: mostly supports and extends, where Drex says no_relation. Part of it is granularity, because Drex judges one sentence pair while the reasoner reads whole ideas. The campaign measures the targeted operation on cases with no prior votes. It is not enabled by default.

## Engineering items

| Item | Finding | Action |
|---|---|---|
| D7 | Root cause found with a 60-point cancellation sweep. When the cancel lands while a Drex S1 request is in flight, that request settles as an unknown attempt and, by design, is never resent, so its idea pair is never reasoned. The test assumed a full graph after resume. A separate real gap was also found and fixed: reasoner mode ignored escalations from a re-planned job's earlier S1 answers (shared pairs). | Test expectation corrected (a missing relation is allowed only behind an `uncertain` S1 request). Shared observations escalate. Sweep: 0 unexplained failures in 120 instants. |
| D8 | The status fix is offline-tested (2 → 0) | Live confirmation in the campaign (one edit on the run-2 profile) |
| O1 | The wrapper logged "dispatch" before pacing | The wrapper now logs `queued`, and the adapter logs `dispatch` at the actual network send (after pacing and the stop check). Test asserts one observed send for one real request. |
| Baseline | 8 failures (runtime schema-17 tripwires, pairing-QR crypto) | Unchanged, documented separately |
