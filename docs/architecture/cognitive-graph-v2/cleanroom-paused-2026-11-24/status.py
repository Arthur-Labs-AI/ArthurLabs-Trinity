"""Write a compact status summary for a single project."""

import argparse
from pathlib import Path

from pulse import progress
from qualification import database_arguments, write_json


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    database_arguments(parser)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    result = progress(args)
    requests = {(stage, state): count for stage, state, count in result["requests"]}
    write_json(
        args.output_dir,
        "status.json",
        {
            "at": result["at"],
            "s1": requests.get(("one", "finished"), 0),
            "s2": requests.get(("two", "finished"), 0),
            "uncertain": sum(
                count for (_, state), count in requests.items() if state == "uncertain"
            ),
            "pairs": result["observations"],
            "reasons": result["reasons"],
            "dirty": result["dirty"],
        },
    )


if __name__ == "__main__":
    main()
