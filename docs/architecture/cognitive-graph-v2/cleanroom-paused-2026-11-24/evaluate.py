"""Evaluate an archived clean-room snapshot against its historical reference corpus."""

import collections
import csv
import itertools
import json
from pathlib import Path

from qualification import (
    CAMPAIGN,
    project_id,
    project_rows,
    read_json,
    report_arguments,
    require_project_endpoints,
    write_json,
)


def main():
    parser = report_arguments(__doc__)
    parser.add_argument("--project", required=True, type=project_id)
    parser.add_argument("--reference-dir", type=Path, default=CAMPAIGN.parent)
    args = parser.parse_args()
    docs = args.reference_dir

    def read(filename):
        return read_json(args.snapshot_dir, filename)

    def scoped(filename):
        return project_rows(args.snapshot_dir, filename, args.project)

    projections = scoped("cg2_claim_projections.json")
    job_rows = scoped("cg2_evolution_jobs.json")
    embeddings = scoped("embeddings.json")
    runs = {row["id"] for row in scoped("cg2_semantic_runs.json")}
    observations = read("cg2_semantic_observations.json")
    if any(row["run_id"] not in runs for row in observations):
        raise ValueError(
            "snapshot includes observations outside the selected project's runs"
        )
    obs = [row["payload"] for row in observations]
    rels = [row["payload"] for row in scoped("cg2_claim_relations.json")]
    for row in obs:
        require_project_endpoints(row["input"], args.project)
    for row in rels:
        require_project_endpoints(row["observation"]["input"], args.project)

    old = json.loads((docs / "semantic-audit-2026-11-23/corpus.json").read_text())
    oldnum = {x["number"]: x for x in old}
    source = {x["id"]: x for x in read("sources.json")}
    bysource = {x["object_id"]: x["payload"]["claims"] for x in projections}
    numbers = {
        s["id"]: x["number"]
        for s in source.values()
        for x in old
        if x["source"] == {"title": s["title"], "body": s["body"]}
    }
    bytitle = {x["title"]: x for x in source.values()}
    claims = {
        a["id"]: {"number": numbers[oid], "ordinal": i + 1, "source": source[oid], **a}
        for oid, rows in bysource.items()
        for i, a in enumerate(rows)
    }
    by_pair = {
        tuple(sorted([x["input"]["pair"]["a"], x["input"]["pair"]["b"]])): x
        for x in obs
    }
    relpair = {
        tuple(
            sorted(
                [
                    x["observation"]["input"]["pair"]["a"],
                    x["observation"]["input"]["pair"]["b"],
                ]
            )
        ): x
        for x in rels
    }
    # Explicit source-assertion alignment, reviewed against complete source bodies.
    # Each index here addresses this fresh extraction only, not historical claim IDs.
    mapidx = {
        "2.2": [1],
        "14.2": [2],
        "26.1": [1, 2],
        "26.2": [3],
        "28.1": [1],
        "28.2": [2],
        "34.2": [3],
    }

    def aligned(label):
        n, k = map(int, label.split("."))
        s = bytitle[oldnum[n]["source"]["title"]]
        return [
            bysource[s["id"]][i - 1]["id"]
            for i in mapidx.get(label, [k])
            if i <= len(bysource[s["id"]])
        ]

    def verdict(o, stage):
        if not o or not o.get(stage):
            return None
        return o[stage]["judgement"]["verdict"]

    def summarise(idsA, idsB):
        rows = []
        for a, b in itertools.product(idsA, idsB):
            key = tuple(sorted([a, b]))
            o = by_pair.get(key)
            r = relpair.get(key)
            rows.append(
                {
                    "a": a,
                    "b": b,
                    "a_statement": claims[a]["statement"],
                    "b_statement": claims[b]["statement"],
                    "selected_classified": o is not None,
                    "s1": verdict(o, "one"),
                    "s2": verdict(o, "two"),
                    "effective": verdict(o, "effective"),
                    "classification_failure": o.get("failure") if o else None,
                    "relation_id": r["id"] if r else None,
                    "status": r["status"] if r else None,
                    "reason": r["reason"] if r else None,
                    "kind": r["kind"] if r else None,
                    "direction": r["direction"] if r else None,
                    "native_a": o["input"]["pair"]["a"] if o else None,
                    "native_b": o["input"]["pair"]["b"] if o else None,
                    "selected": o is not None,
                    "decision_completed": o is not None
                    and o.get("effective") is not None,
                }
            )
        return rows

    refs = []
    for r in json.loads(
        (docs / "semantic-audit-2026-11-23/reference.json").read_text()
    ):
        if r["id"] > "R14" and r["id"] < "R27":
            continue
        refs.append(
            {
                "id": r["id"],
                "expected_kind": r["kind"],
                "original_a": r["a"],
                "original_b": r["b"],
                "a_source": oldnum[int(r["a"].split(".")[0])]["source"],
                "b_source": oldnum[int(r["b"].split(".")[0])]["source"],
                "alignment_note": "Original source assertion; fresh compound splits are evaluated separately. R10 rationale is incompletely projected as a requirement."
                if r["id"] == "R10"
                else "Original source assertion aligned to fresh extraction; compound endpoints can have multiple counterparts.",
                "pairs": summarise(aligned(r["a"]), aligned(r["b"])),
            }
        )
    write_json(args.output_dir, "reference-evaluation.json", refs)
    selected = set()
    for j in job_rows:
        if not j.get("plan") or not j["plan"].get("discovery"):
            continue
        for e in j["plan"]["discovery"].get("entries", []):
            if e.get("admission"):
                selected.add(
                    tuple(
                        sorted(
                            [e["pair"]["focus"]["claim"], e["pair"]["other"]["claim"]]
                        )
                    )
                )
    with (docs / "arthurlabs-playground.tsv").open(encoding="utf-8") as stream:
        languages = {
            row["title"]: row["language"]
            for row in csv.DictReader(stream, delimiter="\t")
        }
    mixed = lambda pair: (
        languages[claims[pair[0]]["source"]["title"]]
        != languages[claims[pair[1]]["source"]["title"]]
    )
    idea_pairs = {
        tuple(
            sorted(
                [
                    x["observation"]["input"]["a"]["snapshot"]["key"]["object"],
                    x["observation"]["input"]["b"]["snapshot"]["key"]["object"],
                ]
            )
        )
        for x in rels
        if x["status"] == "suggested"
    }
    connected = set(itertools.chain.from_iterable(idea_pairs))
    stats = {
        "ideas": len(source),
        "claims": len(claims),
        "projections": dict(
            collections.Counter(x["payload"]["status"] for x in projections)
        ),
        "vectors": sum(x["vector_bytes"] is not None for x in embeddings),
        "unique_selected": len(selected),
        "unique_observed": len(by_pair),
        "unique_completed_decisions": sum(
            x.get("effective") is not None for x in by_pair.values()
        ),
        "observations": len(obs),
        "mixed_selected": sum(mixed(k) for k in selected),
        "mixed_observed": sum(mixed(k) for k in by_pair),
        "mixed_completed_decisions": sum(
            mixed(k) and o.get("effective") is not None for k, o in by_pair.items()
        ),
        "positive_classifications": sum(
            verdict(x, "effective") is not None
            and verdict(x, "effective").get("detail", {}).get("outcome") == "relation"
            for x in obs
        ),
        "statuses": dict(
            collections.Counter(x["status"] + ":" + x["reason"] for x in rels)
        ),
        "connected_idea_pairs": len(idea_pairs),
        "connected_ideas": len(connected),
        "isolated": [s["title"] for oid, s in source.items() if oid not in connected],
    }
    write_json(args.output_dir, "evaluation.json", stats)
    gcases = []
    byoldid = {
        a["id"]: f"{x['number']}.{i + 1}"
        for x in old
        for i, a in enumerate(x["payload"]["claims"])
    }
    for g in json.loads(
        (
            docs / "verification-correctness-2026-11-23/grounded-source-audit.json"
        ).read_text()
    ):
        labels = [byoldid[g["sides"][side]["claim"]["id"]] for side in ["a", "b"]]
        # The former restart identifier/no-repeat assertion was split in this run.
        ga = aligned(labels[0])
        gb = aligned(labels[1])
        if g["case"] == "G05":
            gb = [
                a["id"]
                for a in bysource[bytitle[oldnum[34]["source"]["title"]]["id"]][:2]
            ]
        gcases.append(
            {
                "case": g["case"],
                "original_source_review": g["semantic_assessment"],
                "kind": g["kind"],
                "original_assertions": {
                    k: v["claim"]["statement"] for k, v in g["sides"].items()
                },
                "pairs": summarise(ga, gb),
                "coverage_note": "No fresh claim: baseline source extraction timed out; cannot claim policy prevention from absence."
                if g["case"] in ["G07", "G08", "G09"]
                else "Aligned by original source assertions.",
            }
        )
    write_json(args.output_dir, "prior-grounded-case-evaluation.json", gcases)
    # Keep all fresh statements and native metadata alongside original source text.
    review = []
    for oid, s in source.items():
        review.append({"number": numbers[oid], "source": s, "claims": bysource[oid]})
    write_json(
        args.output_dir, "source-claims.json", sorted(review, key=lambda x: x["number"])
    )

    counts = {}
    for stage in ["one", "two", "effective"]:
        counts[stage] = dict(
            collections.Counter(
                json.dumps(verdict(o, stage), sort_keys=True)
                for o in obs
                if verdict(o, stage) is not None
            )
        )
    counts["s1_s2_disagreements"] = sum(
        verdict(o, "one") is not None
        and verdict(o, "two") is not None
        and verdict(o, "one") != verdict(o, "two")
        for o in obs
    )
    write_json(args.output_dir, "decision-counts.json", counts)


if __name__ == "__main__":
    main()
