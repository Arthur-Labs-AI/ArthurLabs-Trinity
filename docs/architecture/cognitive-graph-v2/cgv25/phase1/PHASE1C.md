# CGv2.5 Phase 1c: unified evidence-producing reasoner (acceptance report)

Branch `codex/cg25-phase1`. Offline only: native tests with fixture and saved-shape responses. No live inference was sent.

## What changed

| Area | Change |
|---|---|
| `graph_v2/reasoner.rs` (new) | The pure contract (`cg25.reasoner.1`): request types, wire input, strict JSON schema, instructions, exact-citation validation and relation safeguards. |
| `storage/graph_v25_reasoner.rs` (new) | Idea-pair ownership (`cg25_idea_pairs`), the durable request ledger (`cg25_reasoner_requests`), batching per focus, settlement, publication into `cg25_relations` with immutable history, startup recovery, and the stale sweep. |
| `storage/graph_v2_evolution.rs` | `reason_escalated`: with `schedule.reasoner` set, a run executes **Drex S1 only**. Every idea pair with at least one claim pair the gate did not close goes to the reasoner. S2, P4 reading and P4 proof are not invoked. |
| `providers/graph_app.rs` | `AppReasoner`: Muse (`cg25.reasoner.muse.1`) or Luna (`cg25.reasoner.luna.1`) through the existing bounded Luna path. That path keeps the throttle, cost-overrun, step metering, audit log and idempotency key. Output cap 6,144 tokens. |
| `commands/graph_v2.rs` | Owner flag `cg25.reasoner` (requires `native_segments`). Startup converts in-flight reasoner requests to `uncertain` and runs the stale sweep. |
| `graph_v2_concurrency.rs` | `Schedule.reasoner` and `Schedule.verifier`, both `None` by default. |

## Contract

One request has **one focus idea and at most 4 escalated partners**. Each idea shows at most 24 native segments (hinted segments first), each at most 1,200 bytes. The wire input is capped at 48 KiB. Partners appear only as `P1..P4`, never as object IDs.

For each partner the reasoner returns 0–3 relations, plus an abstain value (`none`, `no_relation`, `insufficient_evidence`, `ambiguous`). Each relation carries:

- kind and direction (`focus_to_partner`, `partner_to_focus`, `symmetric`)
- exact `focus_quotes` and `partner_quotes` as `{segment, quote}`, where segment `-1` is the title
- subject alignment, action alignment, scope and conditions
- the strongest competing interpretation (kind, `no_relation` or `none`, with a reason)
- an uncertainty level

The schema has **no verification field**, and the instructions say the reasoner does not verify. Drex votes are kept on the hints for agreement but are **never placed on the wire** (tested), so the two signals stay independent.

## Validation (native, in `reasoner::validate`)

- **Exact citations.** Every quote must be a unique substring of the cited segment (or the title). Quotes map to `Span`s with exact UTF-8 offsets bound to the request's revision. Each side needs at least one body citation.
- **No evidence mixing.** Focus quotes resolve only against the focus, and partner quotes only against that partner.
- **Whole-response failures.** An unknown or repeated partner alias, or any field outside the schema, fails the whole response, and its pairs are released.
- **Relation safeguards** (reject, never upgrade):
  - The direction shape must match the kind.
  - A `different_referent` subject is rejected.
  - **contradicts** needs the same referent, an opposed or compatible action that is not distinct or unclear, a scope that is not disjoint, and conditions that do not conflict.
  - **duplicates** needs the same referent, the same action and the same scope.
  - **supersedes** needs the same referent, an action that is not distinct, and uncertainty that is not high.
  - A dependency (depends_on, derived_from) is rejected when it is underdetermined.
  - A competing interpretation equal to the proposed kind is rejected.
- **Multiple relations per pair** are allowed, after de-duplicating (kind, direction). Inconsistent sets (contradicts with duplicates or supports) are all rejected and the pair stays unresolved.

## Ownership, ledger, cancellation, crash

- Pairs are claimed and the request row is inserted `in_flight` in **one transaction before dispatch**. A pair that is `claimed` or `resolved` is skipped. Only `failed` pairs can be claimed again.
- A stop or permission revoke after the provider permit but before dispatch releases the pairs (`failed`) and records that nothing was dispatched.
- An `UnknownAttempt` or `Timeout` settles the request as `uncertain`. Its pairs stay claimed and are never resent automatically. In-flight rows found at startup become `uncertain`.
- Publication re-checks the permission generation and every endpoint's current revision inside the publishing transaction. A stale endpoint is not published.

## Tests (all pass)

Contract (`graph_v2::reasoner::tests`, 9):
- the schema is strict and the wire input hides object IDs and Drex votes
- exact spans and symmetric ordering
- invented, mixed, unknown-segment, title-only, non-unique and too-short quotes are rejected
- **false contradiction on distinct actions is blocked**
- **supersession endpoints follow the stated direction**, and a symmetric supersession is rejected
- **multiple relations per pair**, and inconsistent sets are rejected
- unknown or repeated partners fail the response, and an extra `verified` field is malformed
- a **bilingual EN↔BG duplicate** is accepted with exact Cyrillic spans
- oversized or 5-partner requests are refused before dispatch

End-to-end (`phase0b`, 12-idea bilingual fixture, 4 concurrent jobs, native segments):
- `reasoner_mode_publishes_evidence_relations_without_s2_p1_or_p4`: 0 S2 calls, 0 P1 calls, 0 P4 attempts. Contradicts Offline↔Online and extends Encrypted sync→Sync are published. Every idea revision pair is dispatched at most once. Every pair is resolved.
- `an_unknown_reasoner_attempt_is_never_resent`: every request is `uncertain`. A later healthy run makes 0 reasoner calls.
- `a_definite_reasoner_failure_releases_pairs_and_an_edit_rebinds_revisions`: failed pairs are released. An edit publishes against the new revision. A further edit stales the relation, with history.
- `cancelling_reasoner_mode_resumes_without_repeating_a_successful_dispatch`: a stop at 300 ms (6 requests sent) and then a resume (15) send the union of idea pairs at most once, with the full relation set.

## Cross-source Drex batching

Investigated in Phase 1a and not changed here. Run 3 averaged **2.39 claim pairs per Drex request** (611 requests for 1,463 claim pairs), because each source run batches only its own candidates. Fewer Drex requests now come from three places:

1. Fewer claim pairs: 82 native segments against 110 P1 claims gives about 0.56× as many claim pairs on the same idea pairs.
2. The reasoner reads whole idea pairs, so Drex no longer has to feed S2 one claim pair at a time.
3. Larger in-run batches, to be qualified against the Drex batch limit (see the final qualification plan).

## Not done in Phase 1c

- No live reasoner answers yet. The prompt's real semantic quality is **unqualified**. Instructions and schema are versioned so they can be revised without touching validation.
- Streaming within a job is not used in reasoner mode. Reasoner batches for one focus run concurrently under the shared limiter, and the S1 lane completes before the reasoner starts within that job. Cross-source pipelining still overlaps different sources' Drex and reasoner work.
