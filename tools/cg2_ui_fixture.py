"""Loopback-only provider fixtures for the debug CGv2 Connections journey."""
import json
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

ASSERTION = "The ceramic tile is blue."
SLOT = {"assertion": 0, "additional_assertions": []}
READING = {"link": "equivalent_commitments", "scope": "applicable",
           "reference_side": None, "a": SLOT, "b": SLOT}
pending = None


def respond(path, body):
    global pending
    if path == "/v1/embeddings":
        assert body["model"] == "text-embedding-3-small" and body["dimensions"] == 1536
        return {"model": body["model"], "usage": {"prompt_tokens": 5 * len(body["input"])},
                "data": [{"index": i, "embedding": [1.0] + [0.0] * 1535}
                         for i, _ in enumerate(body["input"])]}
    if path == "/v1/systemone":
        assert body["model"] == "drex-max-v1.1"
        answers = {key: {"type": "choice", "choice": "duplicates", "confidence": 0.91,
                         "probabilities": {kind: float(kind == "duplicates") for kind in question["criteria"]}}
                   for key, question in body["questions"].items()}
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
        assert max_output == 2048 and payload["body"] == ASSERTION
        output = {"status": "complete", "claims": [{
            "statement": ASSERTION, "subject": "The ceramic tile", "predicate": "is blue",
            "value": None, "polarity": "positive", "modality": "fact", "epistemic_status": "asserted",
            "anchors": [{"field": "body", "quote": ASSERTION}], "context": [], "context_group": None,
            "conditions": [], "quantifiers": [], "scope": None, "time": None,
        }]}
    elif schema == "cg2_scr_classification":
        assert max_output == 4096
        output = {"answers": [{"candidate_id": pair["candidate_id"], "reading": READING}
                             for pair in payload["pairs"]]}
    elif schema == "cg2_scr_blind_reading":
        assert max_output == 2048 and "prior_hypothesis" not in payload and "proposal" not in payload
        output = {"reading": READING}
    else:
        assert schema == "cg2_scr_evidence_review" and max_output == 2048 and "proposal" not in payload
        output = {"reading_applicability": "satisfied", "a_modality": "fact", "b_modality": "fact",
                  "subject": "same_referent", "other_competitor_unresolved": False,
                  "rivals": {
                      "extends": {"reason": "separate_proposition", "a_evidence": 0, "b_evidence": 0},
                      "supports": {"reason": "no_independent_justification", "a_evidence": 0, "b_evidence": 0},
                  }, "reviewed_a_context": [], "reviewed_b_context": []}
    print(schema, flush=True)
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
        time.sleep(1.4 if not self.path.endswith("input_tokens") else 0.1)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


if __name__ == "__main__":
    with HTTPServer(("127.0.0.1", 15492), FixtureHandler) as server:
        server.serve_forever()
