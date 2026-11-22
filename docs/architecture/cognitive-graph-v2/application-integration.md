# CGv2 in Arthur Studio

## Application behavior

Use **Find connections** in the existing **Connections** screen. Its navigation, map, list and manual connection controls keep their existing layout. Projects with a selected CGv2 embedding identity use the native CGv2 worker. The action discloses provider exposure and the reservation before starting, then shows actual worker phases in the existing status area. Projects without a selected identity keep their existing inference path. No project is migrated.

- `cg2_graph` returns current claim projections and keyset-paged relationships. It checks the project and both sources before returning relation evidence. Revision changes mark obsolete relations stale on read, and moves hide relationships from projects that no longer contain both sources.
- `cg2_history` returns the versioned relation and evidence history within the same visibility boundary. `cg2_processing` returns configured capabilities, active worker phase, current queue depth and durable job history.
- **Settings → AI & Voice → Drex** adds, replaces or removes the write-only Drex credential through the existing native credential commands and storage. OpenAI uses its existing entry. Saving either credential does not start graph analysis.
- `cg2_start` requires per-run consent and a supported project embedding selection. The worker enrolls the project, recovers interrupted jobs and resumes the existing intake. `cg2_cancel` signals the worker to stop. A source retry uses its existing job identity and preserves unknown attempts. The UI polls the same native read model for changes. It has no API for writing claims, edges or proof.

The app uses the dedicated OpenAI embeddings adapter, Drex Max v1.1 with `drex.systemone.examples.2`, and the existing Luna extraction, S2 and blinded P4 wire operations. The app's diagnostic namespace uses the rules of `cg2.drex.confidence-first.1`. No calibration receipt is installed. An S1 classification that needs a qualified threshold follows the existing S2 path. The typed native result distinguishes S1 confidence from evidence status. Connections draws Suggested edges as muted dashes and reads their evidence and history from the native commands. **All** includes manual and legacy links, **Verified** includes native Trusted edges, and **Suggested** includes native suggestions. The shared relation index used by other features stays outside this presentation layer.

## Diagnostic and Trusted evidence

The app stores a successful same-model blinded Luna P4 assessment as a diagnostic **Suggested** relationship, with exact evidence that passed the native checks. The native Trusted policy still requires an independently qualified verifier and a distinct verifier identity from the classification models. The app's Luna verifier is admitted only in the diagnostic namespace.

The narrow Trusted path supported by the existing policy is an independently qualified blinded P4 provider with a genuinely distinct model identity. The native verification and storage tests exercise that path with a separate fixture verifier. The app has no qualified live implementation of that provider. Qualifying direct Drex routing is a separate requirement. Production Trusted publication remains NO-GO. The native app is a CONDITIONAL GO for diagnostic validation.

## Bounded live validation plan

Use a new eligible project containing two approved, synthetic documents that assert incompatible connectivity requirements in the same setting. Give each document a single focal claim. The configured identities are OpenAI `text-embedding-3-small` at 1,536 dimensions, `drex-max-v1.1` with `drex.systemone.examples.2`, and `gpt-6-luna` for P1, S2 and both blinded P4 operations. Confirm availability for the actual provider accounts before dispatch. Select the project, open **Connections**, choose **Find connections**, and confirm the disclosure for that run. No test uses private qualification data.

| Operation | Expected bound for the one-pair plan | Configured reservation bound |
| --- | --- | ---: |
| Luna P1 | Two generations with token-count preflights, 24,576 input and 2,048 output tokens per generation | $0.006964 |
| Dedicated OpenAI P2 | Up to two index calls per source, 24,576 input tokens across each source's calls | $0.000986 |
| Drex S1 | One request, enforced 262,144-token provider ceiling | $0.007865 |
| Luna S2 | One generation with token-count preflight, 24,576 input and 4,096 output tokens | $0.004506 |
| Blinded Luna P4 | Reading and, if applicable, proof. Each generation has a preflight and limits of 12,288 input and 2,048 output tokens | $0.004506 |
| Planned one-pair envelope | At most 10 priced requests and five free Luna token-count preflights | $0.024827 |

The conditional envelope assumes extraction produces one claim per source and discovery selects one pair. The embedding bound includes independent rounding for up to two calls per source. Standard input rates per million tokens are $0.02 for embeddings, $0.03 for Drex and $0.10 for Luna. Luna standard output costs $0.50 per million tokens. Request metadata pins the models and disallows substitution. [OpenAI embedding model](https://developers.openai.com/api/docs/models/text-embedding-3-small) · [OpenAI API pricing](https://platform.openai.com/pricing/) · [Drex model limits and prices](https://console.nace.ai/docs/drex/reference/models)

The general **Find connections** entry point enforces $0.12 per source-job step, up to eight steps and $0.96 per authorized run. Each step also admits at most 128 potentially billable operations and at most one free count preflight per such operation. The general run limits are therefore 1,024 potentially billable requests and up to 1,024 count preflights. Pair count is an outcome of P1 and discovery, so the tighter one-pair envelope is conditional. If approval covers only the tight envelope, use a separately bounded one-pair run.

The $5 cumulative diagnostic ledger retains reported usage priced at the configured rates, unresolved per-request holds, outstanding step reservations and historical unclassified envelopes as distinct amounts. The ledger appends a settlement for a finished step and releases the unused portion. Interrupted steps keep their full reservation. Provider usage data and configured rates yield an estimate and may exclude pricing adjustments such as cache hits. Provider invoice amounts remain unavailable in this view. The separate Phase 2A ledger is unaffected. Observed accounting overruns freeze further diagnostic attempts. The worker requires an explicit start to process additional work after restart.

Acceptance checks for the live trial include both current claim projections, embedding retrieval and candidate discovery, Drex and applicable Luna usage, blinded assessment with exact citations, diagnostic status, restart, and invalidation after a source edit. Provider availability, actual usage, end-to-end live cost and live Trusted admission remain unmeasured. This integration used zero paid inference calls.

## Offline validation

The macOS QA bundle ran against loopback endpoints through the real native adapters and SQLite worker. The fixture used two source documents and one manual relationship. **Find connections** showed the in-app consent and actual worker phases. The run made eight simulated paid operations and five count preflights. The map and list can display the resulting native Suggested `duplicates` edge. Its inspector showed two exact source citations, both revisions, separate classifier and verifier provenance, and the native relationship history. The Verified filter hid the suggestion. The shared Ideas graph still showed only the manual relationship.

The suggestion survived an app restart. Editing a source through Ideas hid the stale suggestion in Connections and preserved the manual relationship. This also persisted after a second restart. SQLite kept the original diagnostic evidence and the native read projected the old edge as stale. Seven step envelopes totaled $0.84 and settled to $0.000106 of simulated provider-reported usage at the configured rates. No unsettled holds remained in the fixture run. No provider was billed.

The fixture can be reproduced with the isolated debug build. The saved profile must start absent. The native build allows the fixture feature only on Unix debug builds with the isolated app identifier.

```sh
ARTHUR_CG2_FIXTURE_EXPORT="/absolute/path/dev.kaloyan.arthur.cg2journey" \
  cargo test --offline --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib --features cg2-ui-fixture export_graph_application_journey -- --ignored
python3 -B tools/cg2_ui_fixture.py
```

Build the QA application separately and select its generated bundle. Point the export to the app data directory of this identifier on the test machine.

```sh
npm --prefix apps/arthur run tauri build -- --debug --features cg2-ui-fixture \
  --bundles app --config '{"identifier":"dev.kaloyan.arthur.cg2journey","productName":"Arthur Studio Connections QA"}'
```
