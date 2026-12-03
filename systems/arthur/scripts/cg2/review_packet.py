#!/usr/bin/env python3
"""Create a blinded annotation packet. Output contains no draft answer key."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import random

parser = argparse.ArgumentParser()
parser.add_argument("corpus", type=Path)
parser.add_argument("--order-seed", type=int, required=True)
args = parser.parse_args()
rows = list(csv.DictReader(args.corpus.read_text().splitlines(), delimiter="\t"))
packet = []
for row in rows:
    a, b = row["a"].split(" ¶ "), row["b"].split(" ¶ ")
    packet.append({
        "id": row["id"], "language": row["language"], "object_a": "\n".join(a), "object_b": "\n".join(b),
        "claims": {"a": [], "b": []},
        "pairs": [{"a": i, "b": j, "kind": None, "direction": None, "evidence": [],
                   "counterargument": None, "confidence": None, "ambiguity": None}
                  for i in range(len(a)) for j in range(len(b))]
    })
random.Random(args.order_seed).shuffle(packet)
print(json.dumps({"schema": "cg2.quality.blind-review.1", "ontology": "cg2.ontology.1",
                  "dataset_sha256": hashlib.sha256(args.corpus.read_bytes()).hexdigest(),
                  "reviewer": None, "cases": packet}, ensure_ascii=False, indent=2))
