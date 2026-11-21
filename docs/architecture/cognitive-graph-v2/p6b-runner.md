# P6-B independent diagnostic runner

The runner implements the preselected-pair track of the approved Public Qualification Contract v1.3. The handoff archive is `cg2-public-contract-v1.3-approved-public.zip`, SHA-256 `9c183b3303fddc7a0177183c678037dab1f7892f64273adafa0087fb3e41a2db`. The native test harness is the candidate. The Python CLI prepares its input, records its identity, controls one-time dispatch and recovers interrupted output.

The adaptation starts at P6-A commit `d5ef70be2e66d00221465303bb73f74cd448a1fa`. Freeze the **P6-B runner commit** from a clean checkout. The original P6-A revision lacks this interface. P6-B imports immutable sources into a separate SQLite store for each case, runs P1 extraction and native publication, crosses the extracted claims on the selected A and B objects, then runs P3 System Two, independent SCR review and the P4 native writer. Single-claim diagnostic readings run after graph admission using the existing claim-alone prompt and validator. These readings have no influence on admission. Native P4 evidence, currentness, lifecycle, permission, independent-review and financial checks apply. Graph activation stays confined to the test harness.

The track uses S2 directly. Embedding and System One calls are zero. It measures selected-pair target recovery, including extraction and persistence. The scorer needs a different corpus design for retrieval recall, exhaustive extraction accuracy and whole-graph precision. Repeated sources and swapped pairs get fresh native executions. Use the original public source and revision IDs for cross-case alignment. Native IDs are stable within the durable record of an execution. Provider generation and fresh native IDs can vary across executions.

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
- Source export excludes language, family and swap metadata, strata, reference claims, projections, evidence, labels and review records. The provider gets exact source text for extraction, a candidate-selected claim and native revision for one-claim readings, and the two native claims and source revisions for S2 and independent SCR review. Proof gets the independent reading. The API receives schema and policy instructions, model and native request identifiers. Public manifest and case metadata stay local. Requests use `store: false`. The custodian must verify account retention, training and access controls for this data before authorizing dispatch.

## Output and scorer handoff

| Artifact | Contents |
|---|---|
| `freeze.json` | Commit, binary and input hashes, public contract and manifest hashes, package digest, exact operation plan and runtime toolchain. |
| `cases/NNN/result.json` | `arthur.p6b.runner-result.1`. Public case and A/B bindings, current native projections and extraction dispositions, claim-alone interpretations, pair coverage, semantic observations, named proposals, admission decisions and relation heads read back from storage. |
| `cases/NNN/events.jsonl` | Durable, ordered stage events, attempt IDs, extraction validation, structured model output, verifier reading, proof and context diagnostics, dispositions and dispatch starts. |
| `cases/NNN/spend.jsonl` | One row per generation reservation and settlement, with stage, attempt, pinned model, bounds, reported usage and reconciled or held charge. |
| `cases/NNN/graph.sqlite` | Native source revisions, current projections, raw observations, admission attempts, relation heads and history. Preserve SQLite sidecars when present. |
| `summary.json` or `recovery.json` | `arthur.p6b.cohort-result.1`. Case index, coverage and execution status, read-only recovery of available native state, and provider accounting. |

Use each source binding to join `input.json` with a native revision and stable emitted claim ID. Extraction anchors use half-open UTF-8 byte offsets on title or body. Each independent reading records its claim ID, extraction publication, nullable result and failure. Its excerpts name the original assertion or context slot, zero-based index and exact text. The original range can be recovered by locating the unique text within the anchored slot. Interpretations and evidence remain separately visible.

`semantic.observations` preserves A/B orientation, S2 kind, role assignments, scope, citations and execution failure. `named_proposals_by_candidate` lists the P4 proposals found in the native trace. `admissions_by_candidate` gives the native status, reason and resulting edge where present. Score actual automatic Verified writes from `native_relation_groups` and SQLite. Use the verification attempt and event records to inspect citation roles, exact evidence, applicability, reviewed context and rivals. Treat a recorded `Rejected/NoRelation` without a named proposal according to the v1.3 negative-closure rule. A hold or incomplete case can miss a reference positive.

P1 accepts up to eight claims per document. For each case the runner takes at most four A/B claim combinations in emitted extraction order. It exposes the full projections, total eligible combinations, selected combinations and any `pair_limit`, `no_claim_pairs` or `extraction_incomplete` result. A budget omission or missing endpoint is visible to the independent scorer. The runner records all emitted claims for separate claim-alone interpretation, within the run's accounting limits. A cohort status of `complete` means all case records were durably produced with no accounting halt. Evaluate semantic and coverage failures inside those records.

After output is fixed, the custodian gives the scorer the reference material separately. Align by source revision and semantic equivalence under v1.3, then score interpretation, exact kind and direction, evidence sufficiency, context/applicability and actual Verified precision/recall, including false Verified and missed positives. Report unscorable automatic Verified and coverage gaps as specified by the contract. The runner has no reference-dependent metrics.

## Pinned configuration and cost

| Operation | Pinned model | Maximum input/output tokens | Bound per operation |
|---|---|---:|---:|
| P1 extraction | `gpt-4.1-mini-2025-04-14` | 24,576 / 2,048 | $0.013108 |
| P3 System Two, medium reasoning | `gpt-5.4-mini-2026-03-17` | 24,576 / 4,096 | $0.036864 |
| Claim interpretation, blind pair reading or proof | `gpt-4.1-2025-04-14` | 12,288 / 2,048 each | $0.040960 each |

The projected bound for 80 cases with one claim per side and full proof on every case is **$18.153600** at configured rates, with at most 560 generation requests. The enforced schedule budget for 80 cases is **$92.536960**, with at most 2,400 generation requests. This covers two extractions, four S2 calls, up to eight P4 calls and sixteen claim readings per case. Each generation has at most one input-count request, recorded separately and excluded from the generation cost estimate. These figures are reservation estimates. Actual usage depends on counted input, emitted output, claim counts and the number of positive proposals. Current billing and live provider compatibility have not been verified.

One request is active at a time, with zero retries. The paid ledger fsyncs a reservation before dispatch and reconciles known usage for successful or failed responses. Unknown usage keeps the full reservation and halts the cohort. A reported overrun retains the reservation, reports the provider's estimate separately and halts. Native semantic request totals include logical P3/P4 transactions and must not be added to the physical provider request totals. A dispatch started record shows an attempted transport operation. Only the provider can establish actual invoice charges.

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
  --output "$P6B_PRIVATE_RUN_DIRECTORY"
```

Review the printed `freeze_sha256` and recorded plan, and bind that digest to the custodian's approval and preregistered scoring protocol. Preserve the exact binary and private output. Use a single persistent owner-only directory (`0700`) as the custodian's consumption ledger across candidate revisions and locations. After separate authorization for the exposure and maximum spend, the custodian can supply `OPENAI_API_KEY` securely in the environment and invoke:

```sh
python3 -B tools/p6b_runner.py run \
  --output "$P6B_PRIVATE_RUN_DIRECTORY" --ledger "$P6B_CUSTODIAN_LEDGER" \
  --freeze-sha256 "$P6B_APPROVED_FREEZE_SHA256" \
  --approve approve-one-p6b-diagnostic --max-microusd 92536960
```

An exclusive ledger marker consumes the package digest before dispatch. A crash can leave the digest consumed with no published result. Preserve it and recover only after the worker has exited. Recovery reads existing SQLite and JSONL, keeps dangling reservations charged, preserves torn tails and identifies interrupted and unstarted cases. Recovery cannot dispatch or resume the cohort.

```sh
python3 -B tools/p6b_runner.py recover --output "$P6B_PRIVATE_RUN_DIRECTORY"
```

**Readiness.** The runner is ready for independent diagnostic handoff after offline verification. Paid execution awaits custodian freeze and explicit authorization. Live compatibility, semantic accuracy and production readiness are unqualified. This cohort uses independent AI diagnostic reference material.
