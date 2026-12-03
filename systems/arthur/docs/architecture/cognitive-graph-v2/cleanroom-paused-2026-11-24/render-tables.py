"""Render the two Markdown tables from saved evaluation results."""

from qualification import read_json, report_arguments, write_result


def decision(v):
    if not v:
        return "unfinished"
    d = v.get("detail", {})
    return d.get("kind") or d.get("outcome") or v["state"]


def desc(x):
    if not x["selected"]:
        return "not selected / extraction unavailable"
    if not x["decision_completed"]:
        return "selected; no completed decision"
    if not x["status"]:
        return decision(x["effective"])
    return f"{x['kind']}: {x['status']} / {x['reason']}"


def main():
    args = report_arguments(__doc__).parse_args()

    def get(filename):
        return read_json(args.snapshot_dir, filename)

    lines = [
        "| Case | Original assertions | S1 → S2 | Fresh native disposition |",
        "|---|---|---|---|",
    ]
    for r in get("reference-evaluation.json"):
        pairs = r["pairs"]
        classifications = (
            "; ".join(
                f"{decision(x['s1'])} → {decision(x['s2'])}"
                for x in pairs
                if x["selected"]
            )
            or "not reached"
        )
        outcomes = "; ".join(desc(x) for x in pairs) or "extraction unavailable"
        lines.append(
            f"| {r['id']} | {r['original_a']} → {r['original_b']} ({r['expected_kind']}) | {classifications} | {outcomes} |"
        )
    write_result(args.output_dir, "REFERENCE-TABLE.md", "\n".join(lines) + "\n")
    lines = [
        "| Prior case | Previous independent assessment | Fresh dispositions |",
        "|---|---|---|",
    ]
    for r in get("prior-grounded-case-evaluation.json"):
        lines.append(
            f"| {r['case']} | {r['original_source_review']} | "
            + (
                "; ".join(desc(x) for x in r["pairs"])
                or "no fresh projection; cannot claim policy prevention"
            )
            + " |"
        )
    write_result(args.output_dir, "PRIOR-CASES.md", "\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
