"""Check exact evidence spans, project membership, and policy in a saved snapshot."""

from qualification import project_id, read_json, report_arguments, write_json


def main():
    parser = report_arguments(__doc__)
    parser.add_argument("--project", required=True, type=project_id)
    parser.add_argument(
        "--expected-policy", default="cg2.evidence.11.muse-diagnostic.1"
    )
    args = parser.parse_args()

    def read(filename):
        return read_json(args.snapshot_dir, filename)

    sources = {row["id"]: row for row in read("sources.json")}
    projections = read("cg2_claim_projections.json")
    claims = {
        claim["id"]: sources[row["object_id"]]
        for row in projections
        for claim in row["payload"]["claims"]
    }
    relations = [row["payload"] for row in read("cg2_claim_relations.json")]
    checks = []
    errors = []
    pairs = set()
    for relation in relations:
        relation_id = relation["id"]
        observation = relation["observation"]["input"]
        for side in ("a", "b"):
            key = observation[side]["snapshot"]["key"]
            source = sources.get(key["object"])
            if not source or key["revision"] != source["current_revision_id"]:
                errors.append([relation_id, "revision"])
            if key["project"] != args.project:
                errors.append([relation_id, "project"])
        for evidence in relation["evidence"]:
            source = claims.get(evidence["claim"])
            span = evidence["span"]
            quote = source[span["field"]].encode("utf-8") if source else b""
            start, end = span["start_utf8"], span["end_utf8"]
            ok = (
                source is not None
                and 0 <= start < end <= len(quote)
                and quote[start:end] == span["quote"].encode("utf-8")
            )
            checks.append(ok)
            if not ok:
                errors.append([relation_id, "quote"])
        pairs.add(tuple(sorted((observation["pair"]["a"], observation["pair"]["b"]))))

    write_json(
        args.output_dir,
        "integrity.json",
        {
            "relations": len(relations),
            "unique_claim_pairs": len(pairs),
            "evidence_spans": len(checks),
            "exact_evidence_spans": sum(checks),
            "errors": errors,
            "all_current_policy": all(
                row["policy"] == args.expected_policy for row in relations
            ),
            "trusted_verified": sum(row["status"] == "verified" for row in relations),
        },
    )


if __name__ == "__main__":
    main()
