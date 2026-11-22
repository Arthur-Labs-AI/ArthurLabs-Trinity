"""Loopback-only provider fixtures for the debug CGv2 Connections journey."""
import argparse
import collections
import json
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

ASSERTION = "The ceramic tile is blue."
SLOT = {"assertion": 0, "additional_assertions": []}
READING = {"link": "equivalent_commitments", "scope": "applicable",
           "reference_side": None, "a": SLOT, "b": SLOT}
pending = None
PLAYGROUND = False
DELAY = 1.4
COUNTS = collections.Counter()
EN = "The control plane should assign one owner"
BG = "контролният слой определя само един отговорник"


def equivalent(a, b):
    a = a["projection"]["statement"]
    b = b["projection"]["statement"]
    return (EN in a and BG in b) or (BG in a and EN in b)


def reading(a, b):
    return dict(READING, link="equivalent_commitments" if not PLAYGROUND or equivalent(a, b) else "distinct")


def respond(path, body):
    global pending
    if path == "/v1/embeddings":
        assert body["model"] == "text-embedding-3-small" and body["dimensions"] == 1536
        return {"model": body["model"], "usage": {"prompt_tokens": 5 * len(body["input"])},
                "data": [{"index": i, "embedding": ([1.0, 0.0] if not PLAYGROUND or EN in text or BG in text else [0.0, 1.0]) + [0.0] * 1534}
                         for i, text in enumerate(body["input"])]}
    if path == "/v1/systemone":
        assert body["model"] == "drex-max-v1.1"
        answers = {}
        for key, question in body["questions"].items():
            pair = body["state"][key]
            choice = "duplicates" if not PLAYGROUND or equivalent(pair["A"], pair["B"]) else "no_relation"
            answers[key] = {"type": "choice", "choice": choice, "confidence": 0.91,
                            "probabilities": {kind: float(kind == choice) for kind in question["criteria"]}}
        return {"model": body["model"], "answers": answers,
                "usage": {"input_tokens": 106, "output_tokens": 17}}
    assert body["model"] == "gpt-6-luna"
    if path == "/v1/responses/input_tokens":
        assert "max_output_tokens" not in body
        pending = body
        return {"object": "response.input_tokens", "input_tokens": 100}
    assert path == "/v1/responses"
    generation = dict(body)
    assert generation.pop("store") is False and generation.pop("service_tier") == "default"
    max_output = generation.pop("max_output_tokens")
    assert generation.pop("prompt_cache_options") == {"mode": "explicit"} and generation == pending
    pending = None
    schema = body["text"]["format"]["name"]
    payload = json.loads(body["input"][1]["content"])
    if schema == "cg2_extraction":
        assert max_output == 2048 and (PLAYGROUND or payload["body"] == ASSERTION)
        sentences = payload["body"].split(". ") if PLAYGROUND else [ASSERTION]
        quotes = [text + ("." if i < len(sentences) - 1 else "") for i, text in enumerate(sentences)]
        assert all(quote in payload["body"] for quote in quotes)
        output = {"status": "complete", "claims": [{
            "statement": quote, "subject": "Fixture proposition", "predicate": "states",
            "value": None, "polarity": "positive", "modality": "requirement" if PLAYGROUND else "fact", "epistemic_status": "asserted",
            "anchors": [{"field": "body", "quote": quote}], "context": [], "context_group": None,
            "conditions": [], "quantifiers": [], "scope": None, "time": None,
        } for quote in quotes]}
    elif schema == "cg2_scr_classification":
        assert max_output == 4096
        output = {"answers": [{"candidate_id": pair["candidate_id"], "reading": reading(pair["a"], pair["b"])}
                             for pair in payload["pairs"]]}
    elif schema == "cg2_scr_blind_reading":
        assert max_output == 2048 and "prior_hypothesis" not in payload and "proposal" not in payload
        output = {"reading": reading(payload["a"], payload["b"])}
    else:
        assert schema == "cg2_scr_evidence_review" and max_output == 2048 and "proposal" not in payload
        output = {"reading_applicability": "satisfied", "a_modality": "requirement" if PLAYGROUND else "fact", "b_modality": "requirement" if PLAYGROUND else "fact",
                  "subject": "same_referent", "other_competitor_unresolved": False,
                  "rivals": {
                      "extends": {"reason": "separate_proposition", "a_evidence": 0, "b_evidence": 0},
                      "supports": {"reason": "no_independent_justification", "a_evidence": 0, "b_evidence": 0},
                  }, "reviewed_a_context": [], "reviewed_b_context": []}
    COUNTS[schema] += 1
    print(json.dumps(dict(COUNTS)), flush=True)
    return {"model": body["model"], "status": "completed", "service_tier": "default",
            "usage": {"input_tokens": 99, "output_tokens": 20},
            "output": [{"type": "message", "role": "assistant",
                        "content": [{"type": "output_text", "text": json.dumps(output)}]}]}


class FixtureHandler(BaseHTTPRequestHandler):
    def do_POST(self):
        assert self.headers["Authorization"] == "Bearer cg2-loopback-fixture"
        size = int(self.headers["Content-Length"])
        assert 0 < size < 262144
        reply = json.dumps(respond(self.path, json.loads(self.rfile.read(size)))).encode()
        COUNTS[self.path] += 1
        time.sleep(DELAY if not self.path.endswith("input_tokens") else min(DELAY, 0.02))
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--playground", action="store_true", help="Use authentic multi-source text with scripted semantics, never live inference")
    parser.add_argument("--delay", type=float)
    args = parser.parse_args()
    PLAYGROUND = args.playground
    DELAY = args.delay if args.delay is not None else (0.08 if PLAYGROUND else 1.4)
    with HTTPServer(("127.0.0.1", 15492), FixtureHandler) as server:
        server.serve_forever()
