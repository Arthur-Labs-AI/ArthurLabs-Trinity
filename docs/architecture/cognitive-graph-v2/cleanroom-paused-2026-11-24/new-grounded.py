"""List saved grounded relations awaiting independent review."""

import json
from pathlib import Path

from qualification import CAMPAIGN, read_json, report_arguments, write_json


def main():
    parser = report_arguments(__doc__)
    parser.add_argument(
        "--reviews", type=Path, default=CAMPAIGN / "independent-reviews.json"
    )
    args = parser.parse_args()
    reviewed = json.loads(args.reviews.read_text(encoding="utf-8"))
    relations = []
    for row in read_json(args.snapshot_dir, "cg2_claim_relations.json"):
        relation = row["payload"]
        if relation["reason"] != "grounded" or relation["id"] in reviewed:
            continue
        sides = {}
        for side in ("a", "b"):
            endpoint = relation["observation"]["input"][side]
            sides[side] = {
                "title": endpoint["snapshot"]["title"],
                "body": endpoint["snapshot"]["body"],
                "statement": endpoint["claim"]["statement"],
            }
        relations.append(
            {
                "id": relation["id"],
                "kind": relation["kind"],
                "direction": relation["direction"],
                "sides": sides,
            }
        )
    write_json(args.output_dir, "new-grounded.json", relations)


if __name__ == "__main__":
    main()
