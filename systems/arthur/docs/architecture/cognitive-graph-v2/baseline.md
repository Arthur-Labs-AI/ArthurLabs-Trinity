# Cognitive Graph v1 baseline

The unchanged v1 graph suite ran before ontology implementation at base `56a2e6c415664b5c674df295a90bf58ce484f8f9`. The original suite passed 210 tests with 6 ignored. The P0 rerun added per-kind reporting to the test harness only. Both runs used pinned Cargo dependencies on arm64 macOS 27.2.1, rustc 1.99.1 (`58cf8f9c3`).

| Measurement | Scripted, Recall OFF | Live |
|---|---:|---|
| Candidate recall | 100% (85/85 required partners available) | NOT_RUN |
| Exact admitted-edge precision | 100% (86/86) | NOT_RUN |
| Required-edge recall | 100% (85/85) | NOT_RUN |
| Type accuracy on labelled admissions | 100% (86/86) | NOT_RUN |
| Direction accuracy on labelled directional admissions | 100% (65/65) | NOT_RUN |
| Macro-F1 over observed kinds, including v1 thematic `related_to` | 1.000 (7 kinds) | NOT_RUN |
| Required-edge false-negative rate | 0% (0/85) | NOT_RUN |
| Unlabelled admissions and hard-negative hits | 0 across 99 new objects | NOT_RUN |
| Pair-level false-positive rate | NOT_RUN (historical corpus lacks a complete negative denominator) | NOT_RUN |
| Billable API cost, total and per correct edge | USD 0 for scripted local doubles | NOT_RUN |

The two historical denominators reflect the harness's event scoring. Precision counts new admissions, including allowed optional relations and re-admissions across events. Recall counts required-edge checkpoints including relations already present. P0 computes per-kind F1 as the harmonic mean of those two historical rates and averages observed kinds. For common-six and v2 seven-kind comparisons, use the pair-based scorer and identical checkpoints. The scripted model knows the labels, so its precision and direction measure pipeline behavior. The Recall ON run used the local `ConceptEmbedder` and yielded the same aggregate admission, recall and direction numbers.

[v1-scripted-results.json](v1-scripted-results.json) contains per-kind admission, expected-edge recall and conditional type accuracy from the P0 rerun. The scripted benchmark recorded zero leakage, duplicate persistence, user-relation mutations, retraction failures and idempotence violations, with at most three normal provider requests per event.

## Reproduce the frozen run

The v1 corpus is the built-in `corpus()` plus `corpus_v2()` historical fixture set in the baseline graph benchmark (Git blob `1cd06388a0215325e99d73645123a047b727dc71`). The preflight base has the same algorithm and data as the P0 reporting rerun. Provider doubles, case selection, configuration and optional Recall toggle are pinned by that revision. Prompt source SHA-256s are listed below so a future model run can distinguish changes in templates from changes in judgements. For live runs also archive the actual rendered prompt configuration and response model identifier if the provider exposes it.

| File | SHA-256 |
|---|---|
| `graph/prompt.rs` | `6e850e0d7a46723e0654701cf32ff2ab35d5cf9bbbb892aba7ea41dab884ec5e` |
| `graph/verify_prompt.rs` | `e0bf5f3c5cdf8a6fed9fff6ed78161b1a95dbbf80bf6fbd55649e1d168f301dd` |
| `Cargo.lock` | `6bf6bb8ec1c3ebba16339282fc6700260c28024f9febefec3a86ccc589081d74` |

```sh
manifest=apps/arthur/src-tauri/Cargo.toml
env -u ARTHUR_AB_ONLY cargo test --locked --manifest-path "$manifest" --lib \
  graph::integration_bench::integration_benchmark -- --nocapture
```

Run at the base to reproduce the original aggregate and on the P0 commit to obtain the added `V1_KIND_TOTALS` line. Both use isolated fixture stores.

## Live protocol, currently NOT_RUN

Before running the existing opt-in target, record the authorized ceiling and use a dedicated provider credential or gateway with an enforceable spend cap. The harness counts requests and, for the DeepSeek adapter, usage. It has no enforceable total-dollar limit of its own. Keep provider failures and retries in cost even when contaminated runs are excluded from accuracy summaries.

The OpenAI adapter at this revision requests `gpt-4.1-mini` for proposals and `gpt-6-luna` for verification. The repo's DeepSeek benchmark adapter requests `deepseek-flash`. These are code identifiers, with availability, resolved provider revisions and pricing unverified. For a future authorized run, record the resolved model revisions where available, selected set, prompt and config digests, run IDs, usage, billing and retry counts. Mark unknown revisions explicitly. Use comparable configurations for stochastic repeats. Keep evaluation-side logs private where prompts or artefacts contain sensitive material.

```sh
# Only with the authorized, capped provider configuration described above.
# ARTHUR_LIVE_KEY_FILE is supplied by the operator for the OpenAI option.
manifest=apps/arthur/src-tauri/Cargo.toml
env -u ARTHUR_AB_ONLY ARTHUR_AB_PROVIDER=openai ARTHUR_AB_SET=all ARTHUR_AB_RUNS=3 \
  cargo test --locked --manifest-path "$manifest" --lib \
  graph::integration_bench::live_ab_benchmark -- --exact --ignored --nocapture
```

This command uses the same historical corpus as the scripted run. The native test's existing traces report candidate and stage-level recall, kind/direction, request counts and confusion for covered cases. Join verified-edge counts to actual provider usage and pinned billing terms for cost per correct relation. Do not infer a true-negative denominator from unspecified pairs. P0 performed zero billable calls and no v1/v2 live comparison.
