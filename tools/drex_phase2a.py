#!/usr/bin/env python3
"""Prepare a blind review packet or score a frozen Phase 2A Drex journal locally."""
import argparse
import csv
import hashlib
import json
import random
from collections import Counter
from pathlib import Path

KINDS = (
    "duplicates", "extends", "depends_on", "contradicts",
    "derived_from", "supersedes", "supports", "no_relation",
)
DIRECTIONAL = frozenset(KINDS) - {"duplicates", "contradicts", "no_relation"}
MAIN_LANGUAGES = ("bg", "en")
CORPUS = (Path(__file__).resolve().parent.parent /
          "docs/architecture/cognitive-graph-v2/quality/drex-phase2a.tsv")


def load_corpus(path):
    with path.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    by_id = {row["id"]: row for row in rows}
    if len(by_id) != len(rows):
        raise ValueError("duplicate corpus ID")
    for row in rows:
        kind, direction = row["kind"], row["direction"]
        expected = ({"a_to_b", "b_to_a"} if kind in DIRECTIONAL
                    else {"-"} if kind == "no_relation" else {"symmetric"})
        if kind not in KINDS or direction not in expected:
            raise ValueError(f"invalid reference for {row['id']}")
        for side in ("a", "b"):
            sources = row[side].split(" ¶ ")
            if not 0 <= int(row[f"{side}_slot"]) < len(sources):
                raise ValueError(f"invalid {side} slot for {row['id']}")
    return by_id


def blind(rows, digest, seed, robustness):
    cases = []
    for row in rows.values():
        if not robustness and row["language"] not in MAIN_LANGUAGES:
            continue
        case = {"id": row["id"]}
        for side in ("a", "b"):
            lines = row[side].split(" ¶ ")
            case[side] = {"source": "\n".join(lines), "selected_quote": lines[int(row[f"{side}_slot"])]}
        cases.append({**case, "kind": None, "direction": None, "rationale": None})
    random.Random(seed).shuffle(cases)
    return {"corpus_sha256": digest, "reviewer": None, "cases": cases}


def rate(n, d):
    return {"n": n, "d": d, "rate": n / d if d else None}


def grade(reference, reply):
    semantic = reply.get("semantic")
    if semantic is None:
        return None
    judgement = semantic["judgement"]
    verdict = judgement["verdict"]
    label = verdict.get("detail") if verdict["state"] == "classified" else None
    if label is None and verdict["state"] != "abstain":
        raise ValueError(f"unexpected verdict for {reference['id']}")
    kind = label.get("kind", "no_relation") if label is not None else "uncertain"
    direction = label.get("direction", "-") if label is not None else "-"
    kind_correct = kind == reference["kind"]
    correct = kind_correct and direction == reference["direction"]
    category = None
    if not correct:
        if kind_correct:
            category = "direction"
        elif kind == "uncertain":
            category = "abstention"
        elif kind == "no_relation":
            category = "false_no_relation"
        elif reference["kind"] == "no_relation":
            category = "false_positive"
        else:
            category = "kind_confusion"
    scores = semantic["drex_scores"]
    return {
        "id": reference["id"], "language": reference["language"], "challenge": reference["challenge"],
        "reference": reference["kind"], "reference_direction": reference["direction"],
        "predicted": kind, "predicted_direction": direction,
        "kind_correct": kind_correct, "correct": correct, "error": category,
        "confidence": judgement["confidence"]["self_reported"],
        "margin": scores["margin"], "probabilities": scores["probabilities"],
        "input_tokens": reply.get("input_tokens"), "output_tokens": reply.get("output_tokens"),
        "estimated_microusd": reply.get("estimated_microusd"),
    }


def summarize(planned, replies):
    matrix = {kind: dict.fromkeys((*KINDS, "uncertain"), 0) for kind in KINDS}
    scored = []
    missing = []
    for ref in planned:
        result = grade(ref, replies.get(ref["id"], {}))
        if result is None:
            missing.append({"id": ref["id"], "failure": replies.get(ref["id"], {}).get("failure")})
            continue
        matrix[result["reference"]][result["predicted"]] += 1
        scored.append(result)
    directional = [row for row in scored if row["reference"] in DIRECTIONAL]
    direction_matches = [row for row in directional if row["kind_correct"]]
    kind_correct = sum(row["kind_correct"] for row in scored)
    scored_negatives = sum(row["reference"] == "no_relation" for row in scored)
    confidence_bins = []
    for low, high in zip((0, .5, .7, .8, .9), (.5, .7, .8, .9, 1)):
        group = [row for row in scored if low <= row["confidence"] and
                 (row["confidence"] < high or high == 1)]
        confidence_bins.append({
            "lower": low, "upper": high,
            "joint_accuracy": rate(sum(row["correct"] for row in group), len(group)),
            "mean_confidence": sum(row["confidence"] for row in group) / len(group) if group else None,
        })
    errors = [row for row in scored if row["error"]]
    return {
        "planned": len(planned), "recorded": sum(ref["id"] in replies for ref in planned),
        "scored": len(scored), "missing_or_failed": missing,
        "kind_accuracy": rate(kind_correct, len(scored)),
        "kind_accuracy_over_planned": rate(kind_correct, len(planned)),
        "joint_accuracy": rate(sum(row["correct"] for row in scored), len(scored)),
        "direction_given_correct_kind": rate(sum(row["correct"] for row in direction_matches), len(direction_matches)),
        "kind_and_direction_on_directional_references": rate(sum(row["correct"] for row in directional), len(directional)),
        "false_no_relation": rate(sum(row["predicted"] == "no_relation" and row["reference"] != "no_relation"
                                      for row in scored), len(scored) - scored_negatives),
        "confusion_matrix": matrix,
        "per_kind": {kind: {
            "precision": rate(matrix[kind][kind], sum(counts[kind] for counts in matrix.values())),
            "recall": rate(matrix[kind][kind], sum(matrix[kind].values())),
        } for kind in KINDS},
        "confidence_vs_joint_correctness": confidence_bins,
        "confidence_brier_joint": (sum((row["confidence"] - row["correct"]) ** 2 for row in scored)
                                    / len(scored) if scored else None),
        "errors_by_category": dict(Counter(row["error"] for row in errors)),
        "overconfident_error_ids_at_0_90": [row["id"] for row in errors if row["confidence"] >= .9],
        "decisions": scored,
    }


def score(rows, digest, journal_path):
    with journal_path.open(encoding="utf-8") as stream:
        frozen = json.loads(stream.readline())
        replies = {}
        for line in stream:
            reply = json.loads(line)
            if reply["id"] in replies:
                raise ValueError("duplicate result")
            replies[reply["id"]] = reply
    plan = frozen["plan"]
    if plan["corpus_sha256"] != digest or plan["descriptor"]["model"] not in {
        "drex-max-v1.1", "drex-max-v1.2",
    }:
        raise ValueError("journal does not match the frozen Drex corpus")
    ids = [case for case, _ in plan["requests"]]
    primary_ids = {id for id, row in rows.items() if row["language"] in MAIN_LANGUAGES}
    if (set(ids) not in (primary_ids, set(rows)) or len(ids) != len(set(ids))
            or not set(replies) <= set(ids)):
        raise ValueError("unexpected case inventory")
    planned = [rows[id] for id in ids]
    with journal_path.with_name("spend.jsonl").open(encoding="utf-8") as stream:
        spend = [json.loads(line) for line in stream]
    reservations = {line["number"]: line for line in spend if line["state"] == "reserved"}
    settlements = {line["number"]: line for line in spend
                   if line["state"] in {"reconciled", "uncertain", "overrun"}}
    by_language = {lang: summarize([ref for ref in planned if ref["language"] == lang], replies)
                   for lang in MAIN_LANGUAGES}
    result = {
        "label_status": ("codex_generated_development_reference"
                         if all("codex_frozen_reference" in ref["provenance"]
                                for ref in planned if ref["language"] in MAIN_LANGUAGES)
                         else "editorial_reference_requires_independent_adjudication"),
        "approval_digest": frozen["approval_digest"],
        "primary": summarize([ref for ref in planned if ref["language"] in MAIN_LANGUAGES], replies),
        "by_language": by_language,
        "usage": {
            "reservations": len(reservations),
            "settled_requests": sum(line["state"] == "reconciled" for line in settlements.values()),
            "provider_reported_input_tokens": sum(line.get("input_tokens") or 0 for line in settlements.values()),
            "provider_reported_output_tokens": sum(line.get("output_tokens") or 0 for line in settlements.values()),
            "settled_configured_rate_microusd": sum(line["estimated_microusd"] for line in settlements.values()
                                                    if line["state"] == "reconciled"),
            "held_microusd": sum(line["reserved_microusd"] for number, line in reservations.items()
                                 if settlements.get(number, {}).get("state") != "reconciled"),
            "invoice_microusd": None,
        },
    }
    optional = [ref for ref in planned if ref["language"] == "mixed"]
    if optional:
        result["optional_mixed_robustness"] = summarize(optional, replies)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, default=CORPUS)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--review-seed", type=int)
    group.add_argument("--predictions", type=Path)
    parser.add_argument("--include-robustness", action="store_true")
    args = parser.parse_args()
    rows = load_corpus(args.corpus)
    digest = hashlib.sha256(args.corpus.read_bytes()).hexdigest()
    outcome = (blind(rows, digest, args.review_seed, args.include_robustness)
               if args.review_seed is not None else score(rows, digest, args.predictions))
    print(json.dumps(outcome, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
