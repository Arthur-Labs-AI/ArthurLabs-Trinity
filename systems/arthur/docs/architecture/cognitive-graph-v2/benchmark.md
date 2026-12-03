# Benchmark protocol

## Corpus and annotation

The Rust serde definitions in `src/graph_v2/benchmark.rs`, `claims.rs`, `decision.rs` and `ontology.rs` are the executable schemas for `cg2.corpus.1` and `cg2.run.1`. The loader rejects unknown fields, version mismatches, duplicated claim pairs (including reversed copies), missing closed-world labels, conflicting revision snapshots, invalid directions and unanchored evidence. Corpus files use separate source projects and object IDs per split. Development runs can use train or development. Reserve the evaluation projects for frozen-policy measurements and rotate to new evaluation projects if their results drive tuning. The P0 runner validates the evaluation file structurally. Scoring tests use train and development only.

| Split | Projects | Annotated pairs |
|---|---|---|
| Train | 11 | 11 |
| Development | 6 | 15 |
| Evaluation | 11 | 11 |

The 37 authored and editorially reviewed seed pairs cover BG, EN and mixed-language documents and all seven kinds plus `no_relation`. The development seed contains two checkpoints of a revision lifecycle that changes the same object pair from contradiction to explicit supersession. It also covers a five-claim source, a one-claim source and a non-propositional title. Review was performed during authoring and checked against the predicate definitions and source spans. It is recorded as `p0-editorial-review`. Independent human double annotation has not been performed. The seed establishes format and failure coverage. Expand to 600–1000 carefully annotated pairs and more project scenarios before making quality or release claims.

- Start with an immutable snapshot of title and body. Write independently checkable claims and preserve antecedents, reported speech, modality, polarity, quantifiers, exceptions, temporal scope and environment. Annotate subject, predicate and value where applicable. Use half-open UTF-8 byte offsets and quote the exact original source. The TS capture-provenance offset is a separate code-point contract. A question can have zero asserted claims. Use a context group when a shared antecedent matters.
- Label one primary predicate per unordered claim pair, with explicit direction in ordered A/B coordinates. Opposite statements whose scopes do not overlap are negatives. Distinguish explicit requirement from optional aid, supporting evidence from the origin of a decision, and explicit replacement from different timestamps. For hard negatives record the misleading feature in the rationale.
- Positive labels cite both assertions and necessary context with evidence roles. Record whether the label is explicit or inferred and whether a false positive would have high impact. Record a reviewer, rationale and whether the label was clear or required adjudication. If annotators disagree on a defensible alternate, record the adjudication and acceptable alternative before scoring. If no primary label is defensible, leave it unlabelled in an open-world checkpoint until review. Never manufacture a negative from uncertainty. Production-grade gold requires independent reviewers for contentious cases.
- Use ordered checkpoints with stable object IDs and new revision-scoped claim IDs on substantive edits. Each checkpoint describes the expected current snapshots and primary relations. Mark a checkpoint closed-world only when all cross-object claim pairs are labelled. Named but open-world targets support retrieval/classification while other structurally valid emissions remain unscored. Version the corpus on edits and record the exact SHA-256 of each input file.

## Offline commands

Run at the repository root.

```sh
manifest=apps/arthur/src-tauri/Cargo.toml
seed=docs/architecture/cognitive-graph-v2
cargo test --locked --manifest-path "$manifest" --example cognitive_graph_bench
cargo run --quiet --locked --manifest-path "$manifest" --example cognitive_graph_bench -- validate "$seed"/seed-*.json
cargo run --quiet --locked --manifest-path "$manifest" --example cognitive_graph_bench -- score "$seed/seed-development.json" /path/to/run.json > report.json
```

For a manifest-only smoke test, use the following run document with the actual Git revision and digest (advance versions on change). A stage is `NOT_RUN` when its optional payload is absent. Supply an empty map to indicate an attempted stage with missing predictions. Submit a checkpoint with an empty Verified array to assert that the graph was evaluated and produced zero edges.

```json
{
  "schema": "cg2.run.1",
  "metadata": {
    "run_id": "development-smoke",
    "repository_revision": "<40 or 64 hex digits from git rev-parse HEAD>",
    "corpus_version": "cg2-seed-development-1.0.0",
    "corpus_sha256": "<64 hex digits from validate>",
    "mode": "scripted",
    "track": "v2_seven",
    "seed": 0,
    "stages": {
      "fixture": {
        "provider": "offline",
        "model": "manifest-only",
        "model_revision": "1",
        "prompt_sha256": "<SHA-256 of exact prompt bytes, empty for no prompt>",
        "config_sha256": "<SHA-256 of exact configuration bytes>"
      }
    }
  },
  "cutoffs": []
}
```

## Inputs and scoring

| Run field | Input unit | Output |
|---|---|---|
| `claim_ranks` | Map of pair ID to best positive 1-based retrieval rank under the pinned query policy. Missing means not nominated. | Claim-pair Recall@K and contradiction Recall@K, with numerators and denominators. |
| `object_ranks` | Map of checkpoint ID to object pairs and best positive 1-based retrieval ranks. | Independent object-pair Recall@K. Gold pairs that share an object pair count once at that checkpoint. |
| `classifications` | Map of pair ID to tagged prediction (`{"format":"label","value":{"outcome":"no_relation"}}`, abstention, provider failure, or legacy `related_to`). | Per-kind confusion, one-vs-rest precision/recall/F1/FPR/FNR, exact kind-and-direction accuracy, direction accuracy among matching directional kinds, macro class F1, micro exact-relation F1 and by-language breakdown. Admissible accuracy counts only pre-registered alternatives. |
| `extractions` | Map of checkpoint ID to object ID → extraction, including partial and failed outputs. | Atomic claim count, exact anchor matching and strict normalized contract matching. Strict matching ignores generated claim IDs and anchor ordering. A semantic paraphrase may miss exact match and needs separate human assessment. |
| `verified` | Map of checkpoint ID to emitted Verified judgements, using benchmark pair IDs and revision bindings. | Exact kind/direction, current anchors and gold evidence-role coverage, TP/FP/FN, duplicate/invalid counts, exact closed-world checkpoints and cost per correct Verified relation. Keep attempted but empty checkpoints explicit. |
| `total_cost_microusd` | Actual USD in integer millionths, or absent for unavailable. | Uses all costs, including index setup, extraction, decisions, negative audits, verification and retries. Record provider usage, pricing snapshot and local compute assumptions alongside the run. |

Count each wrong kind or direction for a positive as one false positive and one miss in exact relation metrics. Macro class F1 includes explicit `no_relation` and excludes classes with no gold or predicted instances. Provider failure, missing output and abstention occupy distinct confusion columns and count as incorrect for strict accuracy. Publish coverage counts alongside quality.

Use `common_six` to compare the six shared kinds on identical checkpoints, excluding `supports` gold cases and preserving legacy `related_to` predictions as their own column. Use `v2_seven` for the complete v2 evaluation. Convert v1 object-level candidate ranks independently. A v1 object nomination alone cannot show claim reachability. Review the alignment of v1 object edges to gold claims before counting them as correctly classified or evidence-grounded. Live alignment, extraction and v2 graph adapters belong to the implementation and evaluation phases. The scorer accepts recorded results and makes no requests of its own.

Run matched checkpoints on multiple stochastic repeats, retain manifests and failures, and report uncertainty at the source-project level. Keep strict and admissible accuracy separate. Compare retrieval independently before attributing gains to S1, S2 or evidence verification.
