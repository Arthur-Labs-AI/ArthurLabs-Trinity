# P6-A provider preparation

P6-A is isolated on `feature/cognitive-graph-v2-p6a`, based on clean P5 HEAD `889e167463831aba4985d086206a62ff8437f748`, including its report and measurements. The code is an opt-in native test harness. Production Graph v2 stays disabled.

## Credential and metadata preflight

| Check | Result |
|---|---|
| `OPENAI_API_KEY` | Present |
| `DREX_API_KEY` | Present |
| Original checkout's `.env` | Ignored, untracked and owner-only `0600` after tightening `0644` |
| Tracked `.env.example` | OpenAI placeholder differs from the configured key |
| Exact configured values in Git index and HEAD | No matches |
| `.env` reachable path history | No history found |
| Drex `GET /v1/models` | HTTP 200, pinned `drex-max-v1.1` listed |
| OpenAI `GET /v1/models` | HTTP 200, every selected OpenAI model ID listed |

The metadata requests used fixed HTTPS endpoints, rejected redirects and sent no Knowledge Object text. Results report only selected model presence. The Rust smoke harness reads the original dotenv explicitly, requires a private owner-only regular file, and loads the selected keys into memory. OpenAI uses its named graph credential path with the test memory secret store. The Drex adapter uses the same redacting credential abstraction. Key values, auth headers and raw provider errors are excluded from the diagnostics. The original checkout's source files were untouched.

## Capability status

| Operation | Selected model | Preparation | Live operation |
|---|---|---|---|
| Embedding | `text-embedding-3-small`, 1536 dimensions | Existing P2 transport and vector validator | NOT_RUN |
| Extraction | `gpt-4.1-mini-2025-04-14` | Strict structured claim schema and native quote resolution | NOT_RUN |
| System One | `drex-max-v1.1` | Dedicated documented SystemOne choice adapter and localhost wire fixture | NOT_RUN |
| System Two | `gpt-5.4-mini-2026-03-17` | Existing P3 structured Chat Completions with medium reasoning | NOT_RUN |
| Independent verifier | `gpt-4.1-2025-04-14` | Independent model, separate strict schema, native source grounding | NOT_RUN |

The OpenAI catalog documents structured Chat Completions on the selected text models and embeddings on the selected embedding model. These are account-visible candidates. Operation qualification, real extraction fidelity, classifier calibration and independent semantic-verifier quality are unqualified. The O4-mini snapshot was absent from the account listing. GPT-5 mini was listed but its documentation marks it deprecated. The selected GPT-5.4 mini snapshot is listed and supports the required reasoning setting. [Embeddings](https://developers.openai.com/api/docs/models/text-embedding-3-small) · [GPT-4.1 mini](https://developers.openai.com/api/docs/models/gpt-4.1-mini) · [GPT-5.4 mini](https://developers.openai.com/api/docs/models/gpt-5.4-mini) · [GPT-4.1](https://developers.openai.com/api/docs/models/gpt-4.1) · [GPT-5 mini](https://developers.openai.com/api/docs/models/gpt-5-mini)

Drex uses `POST https://console.nace.ai/v1/systemone`, with pinned identity, one named choice per pair and 14 choices covering seven ontology kinds, permitted directions, `no_relation` and uncertainty. Its selected choice, confidence and usage map into P3. Close probabilities can signal direction or kind ambiguity. Confidence is uncalibrated for this ontology. Drex supplies no evidence references, so positives remain proposals that must escalate. Unsupported labels, response shapes, models, distributions and missing candidates fail closed. [Models API](https://console.nace.ai/docs/drex/api-reference/models) · [SystemOne API](https://console.nace.ai/docs/drex/api-reference/systemone) · [Decisions API](https://console.nace.ai/docs/drex/api-reference/decisions) · [Drex models and rates](https://console.nace.ai/docs/drex/reference/models)

OpenAI extraction asks for unique verbatim quotes and preserves qualifiers. Rust derives UTF-8 offsets so the model need not count bytes. It rejects ambiguous and fabricated quotes. Verification uses another model and schema with independent predicate, applicability and primary-label findings. Each quote is resolved only against the authoritative claim's own source and passes P4's existing span and role checks. The trial verifier stays disabled until a separate operation probe returns an accepted structured assessment. A second request enters P4 and only P4 can persist the edge. The trial does not create a production qualification receipt.

## Prepared smoke run and budget

The [checked-in configuration](p6a-smoke.json) fixes the models and reservation rates. The USD 1 authorization ceiling applies to one run. Configured stage ceilings total USD 0.789324. That is USD 0.039324 for at most three extraction reservations, USD 0.05 for up to three indexing requests, USD 0.1 for one independent verifier probe, and USD 0.6 for the native P3/P4 semantic run. The shared semantic ledger permits at most four requests with no automatic retries. The token and rate arithmetic gives reservation estimates. Invoice totals remain unmeasured.

The synthetic fixtures use an English opening-hours offline requirement, a Bulgarian contradiction under the same scope and a Bulgarian prohibition confined to a time when the kiosk is closed for repair. The last pair is a hard negative with similar vocabulary and disjoint applicability. The runner checks current anchors, qualifier and negation preservation, successful embedding, Drex and S2 results, and independent verification. It persists evidence-accepted relations in a new private SQLite database. The expected final result is one Verified contradiction and no edge for the hard negative. A missed expectation fails the smoke and leaves scoped diagnostics for inspection.

Approval is separate from keys. The runner creates a fresh isolated project's embedding, S1, S2 and verifier grants. A separate one-shot extraction grant is bound to the exact fixture project and sources. The runner stops on unexpected results, uses an existing authoritative native writer and keeps reservations and sanitized stage telemetry. An interrupted run keeps its directory and attempt records. A new attempt requires another explicit approval.

After explicit approval of **one synthetic P6-A run with a maximum spend of USD 1**, run these commands from the isolated P6-A worktree on macOS or Linux. The directory must be fresh and private. The original dotenv is read without shell sourcing.

```sh
run_parent=$(mktemp -d)
ARTHUR_P6A_ENV_FILE="$HOME/Projects/A.R.T.H.U.R/.env" \
ARTHUR_P6A_RUN_DIR="$run_parent/run" \
ARTHUR_P6A_APPROVAL=approve-one-synthetic-run-up-to-usd-1 \
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib providers::graph_smoke::p6a_live_smoke -- --ignored --exact
```

Review `events.jsonl` and `smoke.sqlite` in the new run directory. The log reports stage requests, provider-reported usage where available, reservations, rate-based estimates, and diagnosed errors. The test stays ignored on ordinary regression runs.

## Validation and Git

The metadata checks ran before any inference. **Live model operations remain NOT_RUN and provider inference spend is USD 0.** A small smoke can establish compatibility and exercise orchestration. Semantic accuracy and calibration need broader review independently.

| Validation | Passed | Failed | Ignored |
|---|---:|---:|---:|
| Native provider, Graph v1/v2 and graph storage regression | 329 | 0 | 9 |
| Standalone graph benchmark contracts | 16 | 0 | 0 |

The native run includes seven new offline cases for Drex choice mapping, malformed responses, localhost wire compatibility, approval and credential-file gates, Bulgarian byte anchors, and independent evidence grounding. The ignored cases include the live P6-A smoke. Broader UI and Memory changes were outside the patch.

```sh
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib -- providers:: graph_v2:: graph_v2_classification_runtime:: storage::graph_v2_ graph:: --nocapture
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --example cognitive_graph_bench
```

P6-A changes the dedicated Drex adapter, the fixture-only smoke runner, shared OpenAI structured transport helpers, fixture module visibility and the checked-in smoke plan. The local commit SHA is recorded in the handoff.
