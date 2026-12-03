# P6-B independent diagnostic runner

The runner implements the preselected-pair track of the approved Public Qualification Contract v1.3. The handoff archive is `cg2-public-contract-v1.3-approved-public.zip`, SHA-256 `9c183b3303fddc7a0177183c678037dab1f7892f64273adafa0087fb3e41a2db`. The native test harness is the candidate. The Python CLI prepares its input, records its identity, controls one-time dispatch and recovers interrupted output.

The phase baseline is P6-A commit `d5ef70be2e66d00221465303bb73f74cd448a1fa`. The first P6-B runner at `d066ec91bec4718675ed8003da0716726a51ed14` recorded an S2-only diagnostic. Freeze the current P6-B commit from a clean checkout for the finalized model configuration.

P6-B imports immutable sources into a separate SQLite store for each case. It runs native P1 extraction and publication, selects claim pairs on the two supplied objects, sends them to Drex System One, and follows native P3 routing to Luna System Two. The frozen policy preserves the native confidence, conflict, prerequisite and negative-audit rules. A validated Drex receipt can let eligible unsampled negatives terminate at S1 and eligible positive kinds proceed directly to blinded P4. The current evidence does not qualify such a receipt. Without one, the native route conservatively escalates and has no audit-eligible negatives. Paid P6-B is blocked before its one-time consumption marker. Each observation records route reasons, audit eligibility and stage outputs. See [Drex development calibration](drex-calibration.md).

For P4, `cg2.evidence.9.luna-diagnostic.1` explicitly permits the fixed Drex/Luna manifest and a separate same-model Luna verifier. Native P4 reserves the attempt before dispatch. The verifier receives the exact sources and P1 projections in a fresh blinded request and, when needed, reviews applicability, context and rivals using its own reading in a separate proof request. Both calls exclude the S1 and S2 hypotheses. The native writer applies its evidence, currentness, lifecycle, permission, independent-reading and financial checks. Diagnostic `Verified` remains visible in the benchmark export and in SQLite with its versioned policy and model provenance. Ordinary graph reads show it as `ReviewRequired / PolicyChanged`. The trusted policy `cg2.evidence.9` retains the model-identity guard. Production Trusted UI remains disabled. Single-claim diagnostic readings run after admission using the existing claim-alone prompt and validator, with no influence on the graph decision.

OpenAI documents no embeddings support for Luna. The CGv2 OpenAI embedding adapter therefore fails closed and never substitutes another model. P6-B uses preselected objects and never calls embeddings. Its results support selected-pair target recovery, including extraction and persistence. Retrieval recall, exhaustive extraction accuracy and whole-graph precision require other corpus designs. Repeated sources and swapped pairs get fresh native executions. Use the original public source and revision IDs for cross-case alignment. Native IDs are stable within a durable execution record. Provider outputs and fresh native IDs can vary across executions.

## Blind input

Provide a strict UTF-8 JSON file with version `arthur.p6b.runner-input.1`. The public qualification protocol specifies the allowed information. This version defines its transport envelope. These are all fields.

```json
{
  "schema_version": "arthur.p6b.runner-input.1",
  "objects": [
    {
      "source_id": "example-a",
      "project_id": "example-project",
      "object_id": "object-a",
      "revision_id": "revision-a",
      "title": "Sample stock sheet",
      "body": "The demonstration box contains six paper clips."
    },
    {
      "source_id": "example-b",
      "project_id": "example-project",
      "object_id": "object-b",
      "revision_id": "revision-b",
      "title": "Sample inventory note",
      "body": "Six paper clips are inside the demonstration box."
    }
  ],
  "cases": [
    {"case_id": "example-case", "a_source_id": "example-a", "b_source_id": "example-b"}
  ]
}
```

- IDs are case-sensitive ASCII matching `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`. Source IDs, revision identity triples and case IDs are unique. Every source must be used. A case selects two different objects within one project. Case order is execution order and A/B order defines direction.
- Both text fields are nonblank and copied verbatim. Native limits are 200 Unicode scalars for titles and 2,000 for bodies. Input is limited to 16 MiB and 1–80 cases. Exceeding a limit fails preflight. The paid entry requires exactly 80 cases.
- The separate v1.3 public manifest has the original five metadata fields. The CLI validates its shape and compares case counts. Its package SHA-256 is a custodian-provided binding. The custodian verifies the sealed package, and attests that the blind export matches its exact sources and pairs under the approved analysis. The package itself remains in scorer custody.
- Source export excludes language, family and swap metadata, strata, reference claims, projections, evidence, labels and review records. Luna gets exact source text for extraction and one selected claim with its native source revision for claim-alone readings. Drex, S2 and the blinded pair review receive the two native claims and original source text. S2 receives the Drex hypothesis where available. Proof receives only the verifier's own reading and original source context. Both providers receive operation instructions and IDs. The public manifest and case metadata stay local. Responses requests use `store: false`. The custodian must verify account retention, training and access controls for this data before authorizing dispatch.

## Output and scorer handoff

| Artifact | Contents |
|---|---|
| `freeze.json` | Commit, binary and input hashes, public contract and manifest hashes, package digest, exact operation plan and runtime toolchain. |
| `cases/NNN/result.json` | `arthur.p6b.runner-result.2`. Public case and A/B bindings, current native projections and extraction dispositions, claim-alone interpretations, pair coverage, semantic observations, named proposals, admission decisions and relation heads read back from storage. |
| `cases/NNN/events.jsonl` | Durable, ordered stage events, attempt IDs, extraction validation, structured model output, verifier reading, proof and context diagnostics, dispositions and dispatch starts. |
| `cases/NNN/spend.jsonl` | One row per generation reservation and settlement, with stage, attempt, pinned model, bounds, reported usage and reconciled or held charge. |
| `cases/NNN/graph.sqlite` | Native source revisions, current projections, raw observations, admission attempts, relation heads and history. Preserve SQLite sidecars when present. |
| `summary.json` or `recovery.json` | `arthur.p6b.cohort-result.1`. Case index, coverage and execution status, read-only recovery of available native state, and provider accounting. |

Use each source binding to join `input.json` with a native revision and stable emitted claim ID. Extraction anchors use half-open UTF-8 byte offsets on title or body. Each independent reading records its claim ID, extraction publication, nullable result and failure. Its excerpts name the original assertion or context slot, zero-based index and exact text. The original range can be recovered by locating the unique text within the anchored slot. Interpretations and evidence remain separately visible.

`semantic.observations` preserves A/B orientation, Drex and S2 judgements, native routing and audits, role assignments, scope, citations and execution failures. `named_proposals_by_candidate` lists the P4 proposals found in the native trace. `admissions_by_candidate` gives the native status, reason and resulting edge where present. Score diagnostic Verified writes from `native_relation_groups` and SQLite. Report their same-model provenance and lack of Trusted UI eligibility. Use the verification attempt and event records to inspect citation roles, exact evidence, applicability, reviewed context and rivals. Treat a recorded `Rejected/NoRelation` without a named proposal according to the v1.3 negative-closure rule. A hold or incomplete case can miss a reference positive.

P1 accepts up to eight claims per document. For each case the runner takes at most four A/B claim combinations in emitted extraction order. It exposes the full projections, total eligible combinations, selected combinations and any `pair_limit`, `no_claim_pairs` or `extraction_incomplete` result. A budget omission or missing endpoint is visible to the independent scorer. The runner records all emitted claims for separate claim-alone interpretation, within the run's accounting limits. A cohort status of `complete` means all case records were durably produced with no accounting halt. Evaluate semantic and coverage failures inside those records.

After output is fixed, the custodian gives the scorer the reference material separately. Align by source revision and semantic equivalence under v1.3, then score interpretation, exact kind and direction, evidence sufficiency, context/applicability and actual Verified precision/recall, including false Verified and missed positives. Report unscorable automatic Verified and coverage gaps as specified by the contract. The runner has no reference-dependent metrics.

## Pinned configuration and cost

| Operation | Model and effort | Maximum input/output tokens | Reservation per request |
|---|---|---:|---:|
| P1 extraction | `gpt-6-luna`, none | 24,576 / 2,048 | $0.003482 |
| P3 System One | `drex-max-v1.1`, up to three pairs per request | 262,144 whole request / output unbilled | $0.007865 |
| P3 System Two | `gpt-6-luna`, medium | 24,576 / 4,096 | $0.004506 |
| Single-claim interpretation, blind pair reading or proof | `gpt-6-luna`, none | 12,288 / 2,048 each | $0.002253 each |

Luna uses the exact documented API ID. Both CGv2 OpenAI transport paths reject mismatched model descriptors, payloads or response model IDs. Historical development configurations remain records of their original evaluations. Their old model IDs cannot cross the transport allowlist. The [Luna API reference](https://developers.openai.com/api/docs/models/gpt-6-luna) documents Responses, Chat Completions, Structured Outputs and Standard input/output rates of $0.10/$0.50 per million tokens. The [Responses reference](https://developers.openai.com/api/reference/resources/responses/methods/create) identifies `service_tier: default` as Standard processing. Responses explicitly requests that tier and uses [explicit-only caching with no breakpoints](https://developers.openai.com/api/docs/guides/prompt-caching#explicit-mode). Unexpected tier or cache-write telemetry halts accounting. The [Drex model reference](https://console.nace.ai/docs/drex/reference/models) documents the whole-request cap and the $0.03 per million input-token rate. The [OpenAI token-count reference](https://developers.openai.com/api/reference/resources/responses/subresources/input_tokens/methods/count) documents the count endpoint, which the [OpenAI token guide](https://help.openai.com/en/articles/4936856-understanding-and-counting-tokens) describes as free. The runner validates the count, reserves at the configured rates, enforces the output cap and reconciles against total billed output tokens including reasoning. Offline fixtures validate the request shape, model and tier checks, and ledger arithmetic. Live account access and CGv2 operation compatibility have yet to be measured.

The projected upper estimate for 80 cases with one claim per side, full S2 escalation, both proof calls, and both claim-alone readings is **$2.267760**. The enforced four-pair reservation ceiling for 80 cases is **$8.841600**. It covers per case two extractions, up to four Drex requests, four S2 requests, eight P4 requests and sixteen claim readings. The cohort caps are 320 Drex requests, 2,400 Luna generations and up to 2,400 free input-count requests. The global API endpoints and Standard rates define this local admission ceiling. Invoice totals may differ if a provider violates its usage or pricing contract.

One request is active at a time, with zero retries. The paid ledger fsyncs a reservation before dispatch and reconciles known usage for successful or failed responses. Unknown usage keeps the full reservation and halts the cohort. A reported overrun retains the reservation, records the estimate or anomalous billing telemetry separately and halts. The cohort summary distinguishes Drex dispatches, Luna generation dispatches and Luna input counts. Native semantic request totals include logical P3/P4 transactions and do not count the physical calls inside a P4 attempt.

## Reproduce and hand off

Use macOS or Linux, Python 3.9+, the locked Cargo dependencies cached locally, and the Tauri platform build prerequisites. On a fresh worktree create the ignored frontend asset directory required by the native build. Commands below start from the clean P6-B checkout.

```sh
mkdir -p apps/arthur/dist
cargo test --locked --offline --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib -- providers:: graph_v2:: graph_v2_classification_runtime:: storage::graph_v2_ graph::
python3 -B -m unittest discover -s tools -p test_p6b_runner.py
git rev-parse HEAD
```

Prepare without model calls or credentials. Use an output directory that does not exist and whose parent exists. The public manifest and blind source export must be provided by the independent custodian.

```sh
python3 -B tools/p6b_runner.py prepare \
  --input "$P6B_BLIND_SOURCE_EXPORT" --manifest "$P6B_PUBLIC_MANIFEST" \
  --calibration "$P6B_VALIDATED_DREX_RECEIPT" --output "$P6B_PRIVATE_RUN_DIRECTORY"
```

For offline preparation while calibration is blocked, omit `--calibration`. The resulting freeze cannot be executed. Once the development receipt qualifies, prepare a fresh output and approve its freeze. Review the printed `freeze_sha256` and recorded plan, and bind that digest to the custodian's approval and preregistered scoring protocol. Preserve the exact binary and private output. Use a single persistent owner-only directory (`0700`) as the custodian's consumption ledger across candidate revisions and locations. After separate authorization for the exposure and maximum spend, the custodian can supply `OPENAI_API_KEY` and `DREX_API_KEY` securely in the environment and invoke:

```sh
python3 -B tools/p6b_runner.py run \
  --output "$P6B_PRIVATE_RUN_DIRECTORY" --ledger "$P6B_CUSTODIAN_LEDGER" \
  --freeze-sha256 "$P6B_APPROVED_FREEZE_SHA256" \
  --approve approve-one-p6b-diagnostic --max-microusd 8841600
```

An exclusive ledger marker consumes the package digest before dispatch. A crash can leave the digest consumed with no published result. Preserve it and recover only after the worker has exited. Recovery reads existing SQLite and JSONL, keeps dangling reservations charged, preserves torn tails and identifies interrupted and unstarted cases. Recovery cannot dispatch or resume the cohort.

```sh
python3 -B tools/p6b_runner.py recover --output "$P6B_PRIVATE_RUN_DIRECTORY"
```

**Readiness.** The runner is ready for independent diagnostic handoff after offline verification. Paid execution awaits custodian freeze and explicit authorization. Live compatibility, semantic accuracy and production readiness are unqualified. This cohort uses independent AI diagnostic reference material.
