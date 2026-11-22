# CGv2 in Arthur Studio

## Application behavior

Use **Find connections** in the existing **Connections** screen. Its navigation, map, list and manual connection controls keep their existing layout. Projects with a selected CGv2 embedding identity use the new native worker. The action discloses provider exposure and the reservation before starting, then shows actual worker phases in the existing status area. Projects without a selected identity keep their existing inference path. No project is migrated.

- `cg2_graph` returns current claim projections and keyset-paged relationships. It checks the project and both sources before returning relation evidence. Revision changes mark obsolete relations stale on read, and moves hide relationships from projects that no longer contain both sources.
- `cg2_history` returns the versioned relation and evidence history within the same visibility boundary. `cg2_processing` returns configured capabilities, active worker phase, current queue depth and durable job history.
- **Settings → AI & Voice → Drex** adds, replaces or removes the write-only Drex credential through the existing native credential commands and storage. OpenAI uses its existing entry. Saving either credential does not start graph analysis.
- `cg2_start` requires per-run consent and a supported project embedding selection. The worker enrolls the project, recovers interrupted jobs and resumes the existing intake. `cg2_cancel` signals the worker to stop. A source retry uses its existing job identity and preserves unknown attempts. The UI polls the same native read model for changes. It has no API for writing claims, edges or proof.

The app uses the dedicated OpenAI embeddings adapter, Drex Max v1.1 with `drex.systemone.examples.2`, and the existing Luna extraction, S2 and blinded P4 wire operations. The app's diagnostic namespace uses the rules of `cg2.drex.confidence-first.1`. No calibration receipt is installed. An S1 classification that needs a qualified threshold follows the existing S2 path. The typed native result distinguishes S1 confidence from evidence status.

## Diagnostic and Trusted evidence

The app stores a successful same-model blinded Luna P4 assessment as a diagnostic **Suggested** relationship, with exact evidence that passed the native checks. The native Trusted policy still requires an independently qualified verifier and a distinct verifier identity from the classification models. The app's Luna verifier is admitted only in the diagnostic namespace.

The narrow Trusted path supported by the existing policy is an independently qualified blinded P4 provider with a genuinely distinct model identity. The native verification and storage tests exercise that path with a separate fixture verifier. The app has no qualified live implementation of that provider. Qualifying direct Drex routing is a separate requirement. Production Trusted publication remains NO-GO. The native app is a CONDITIONAL GO for diagnostic validation.

## Bounded live validation plan

Use a new eligible project containing two approved, synthetic documents that assert incompatible connectivity requirements in the same setting. Give each document a single focal claim. Confirm the locked OpenAI embedding identity and provider credentials. Select the project, open **Connections**, choose **Find connections**, and confirm the disclosure for that run. No test uses private qualification data.

| Operation | Expected bound for the one-pair plan | Configured reservation bound |
| --- | --- | ---: |
| Luna P1 | Two generations with token-count preflights, 24,576 input and 2,048 output tokens per generation | $0.006964 |
| Dedicated OpenAI P2 | Up to two index calls per source, 24,576 input tokens across each source's calls | $0.020000 |
| Drex S1 | One request, enforced 262,144-token provider ceiling | $0.007865 |
| Luna S2 | One generation with token-count preflight, 24,576 input and 4,096 output tokens | $0.004506 |
| Blinded Luna P4 | Reading and, if applicable, proof. Each generation has a preflight and limits of 12,288 input and 2,048 output tokens | $0.004506 |
| Planned one-pair envelope | At most 10 priced requests plus free Luna token-count preflights | $0.043841 |

The one-pair envelope assumes extraction produces one claim per source and discovery selects one pair. The application enforces a separate hard reservation of $0.12 per source-job step, up to eight steps and $0.96 per authorized run. Those holds are conservative, durable and non-refundable. An independent application diagnostic ledger caps cumulative holds at $5. Its holds are distinct from the Phase 2A experiment ledger and from provider invoices. The worker requires a fresh interactive start for any further processing after a restart. An interrupted or otherwise unresolved P1 dispatch is held for the same source revision. Observed accounting overruns freeze further diagnostic attempts. Revision and permission fences continue to guard the model calls and result publication.

Acceptance checks for the live trial include both current claim projections, embedding retrieval and candidate discovery, Drex and applicable Luna usage, blinded assessment with exact citations, diagnostic status, restart, and invalidation after a source edit. Provider availability, actual usage, end-to-end live cost and live Trusted admission remain unmeasured. This integration used zero paid inference calls.

## Offline validation

The native fixture pipeline persisted five claims including Bulgarian text, a directed extension and a symmetric contradiction. Its tests check the native graph projection, anchored source quotations, separate classifier and verifier provenance, relation history, empty and out-of-scope projects, and invalidation after a source edit. The existing Connections renderer retains its layout. Diagnostic relations remain in the CGv2 tables, accessible through typed native reads. They are excluded from the existing Connections map until Trusted integration is qualified.

Native regressions also cover restart recovery, cancelled work, bounded reservations and the distinction between grounded diagnostic suggestions and Trusted evidence. The Connections tests exercise the existing analysis action with the typed bridge.

The final Rust library suite reported 1,444 passes, 48 skips and five pre-existing failures in pairing and the native security registry. The graph subset reported 138 passes and 18 skips. The targeted UI run reported 37 passes. The full frontend run reported 648 passes and one intermittent failure in an Ideas inspector test, which also failed on the starting commit. The production frontend build passed.
