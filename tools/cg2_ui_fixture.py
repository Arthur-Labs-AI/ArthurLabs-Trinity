"""Loopback-only provider fixtures for the debug CGv2 Connections journey."""
import argparse
import collections
import json
import pathlib
import time
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ASSERTION = "The ceramic tile is blue."
SLOT = {"assertion": 0, "additional_assertions": []}
READING = {"link": "equivalent_commitments", "scope": "applicable",
           "reference_side": None, "a": SLOT, "b": SLOT}
pending = None
PLAYGROUND = False
CG25 = False
DELAY = 1.4
CORPUS = json.loads((pathlib.Path(__file__).resolve().parent / "cg25_fixture_corpus.json").read_text())
COUNTS = collections.Counter()
LOCK = threading.Lock()
EN = "The control plane should assign one owner"
BG = "контролният слой определя само един отговорник"


def equivalent(a, b):
    a = a["projection"]["statement"]
    b = b["projection"]["statement"]
    return (EN in a and BG in b) or (BG in a and EN in b)


def reading(a, b):
    return dict(READING, link="equivalent_commitments" if not PLAYGROUND or equivalent(a, b) else "distinct")


def cg25_vector(text):
    """Scripted embedding: ideas in a scripted pair share a direction, every other idea has its own."""
    body = {idea["title"]: idea["body"] for idea in CORPUS["ideas"]}
    groups = [[r["source"], r["target"]] for r in CORPUS["relations"]] + CORPUS.get("related_only", [])
    index = {}
    for g, titles in enumerate(groups):
        for title in titles:
            index[body[title]] = g
    for n, idea in enumerate(CORPUS["ideas"]):
        index.setdefault(idea["body"], len(groups) + n)
    hit = [g for sentence, g in index.items() if sentence in text]
    g = hit[0] if hit else len(index) + 1
    return [1.0 if i == g else 0.0 for i in range(1536)]


def cg25_specs():
    """Scripted relations keyed by the unordered pair of body sentences."""
    body = {idea["title"]: idea["body"] for idea in CORPUS["ideas"]}
    return {frozenset((body[r["source"]], body[r["target"]])): dict(r, source_text=body[r["source"]]) for r in CORPUS["relations"]}


def cg25_drex_choice(a, b):
    """Drex's scripted System One label for statements A and B (never a live model)."""
    spec = cg25_specs().get(frozenset((a, b)))
    if spec is None or spec["drex"] != "agree":
        return "no_relation"
    if spec["kind"] in ("duplicates", "contradicts"):
        return spec["kind"]
    return spec["kind"] + ("_a_to_b" if spec["source_text"] == a else "_b_to_a")


def cg25_reasoner(body, payload):
    """Scripted Reasoner Contract v1/v2 output over the exact request segments."""
    v2 = "focus_status" in body["text"]["format"]["schema"]["properties"]["partners"]["items"]["properties"]["relations"]["items"]["properties"]
    specs = cg25_specs()
    focus = payload["focus"]["segments"][0]
    partners = []
    for partner in payload["partners"]:
        seg = partner["segments"][0]
        spec = specs.get(frozenset((focus["text"], seg["text"])))
        relations = []
        if spec is not None:
            symmetric = spec["kind"] in ("duplicates", "contradicts")
            direction = "symmetric" if symmetric else ("focus_to_partner" if spec["source_text"] == focus["text"] else "partner_to_focus")
            subject, action, scope, conditions = spec["alignment"]
            relation = {"kind": spec["kind"], "direction": direction,
                        "focus_quotes": [{"segment": focus["segment"], "quote": focus["text"]}],
                        "partner_quotes": [{"segment": seg["segment"], "quote": seg["text"]}],
                        "subject": subject, "action": action, "scope": scope, "conditions": conditions,
                        "competing": {"kind": "none", "why": "No competing reading applies."}, "uncertainty": "low"}
            if v2:
                def status(values):
                    return {"force": values[0], "type": values[1], "time": values[2]}
                source_is_focus = spec["source_text"] == focus["text"]
                a, b = (spec["source_status"], spec["target_status"]) if source_is_focus else (spec["target_status"], spec["source_status"])
                relation["focus_status"], relation["partner_status"] = status(a), status(b)
            relations.append(relation)
        partners.append({"partner": partner["partner"], "relations": relations,
                         "abstain": "none" if relations else "no_relation"})
    return {"partners": partners}


def respond(path, body):
    global pending
    if path == "/v1/embeddings":
        assert body["model"] == "text-embedding-3-small" and body["dimensions"] == 1536
        return {"model": body["model"], "usage": {"prompt_tokens": 5 * len(body["input"])},
                "data": [{"index": i, "embedding": (cg25_vector(text) if CG25 else ([1.0, 0.0] if not PLAYGROUND or EN in text or BG in text else [0.0, 1.0]) + [0.0] * 1534)}
                         for i, text in enumerate(body["input"])]}
    if path == "/v1/systemone":
        assert body["model"] == "drex-max-v1.2"
        answers = {}
        for key, question in body["questions"].items():
            pair = body["state"][key]
            if CG25:
                choice = cg25_drex_choice(pair["A"]["projection"]["statement"], pair["B"]["projection"]["statement"])
            else:
                choice = "duplicates" if not PLAYGROUND or equivalent(pair["A"], pair["B"]) else "no_relation"
            answers[key] = {"type": "choice", "choice": choice, "confidence": 0.91,
                            "probabilities": {kind: float(kind == choice) for kind in question["criteria"]}}
        return {"model": body["model"], "answers": answers,
                "usage": {"input_tokens": 106, "output_tokens": 17}}
    assert body["model"] == "gpt-6-luna"
    if path == "/v1/responses/input_tokens":
        assert "max_output_tokens" not in body
        # Concurrent runs interleave preflights and generations: remember every outstanding preflight.
        pending = (pending or []) + [body]
        return {"object": "response.input_tokens", "input_tokens": 100}
    assert path == "/v1/responses"
    generation = dict(body)
    assert generation.pop("store") is False and generation.pop("service_tier") == "default"
    max_output = generation.pop("max_output_tokens")
    assert generation.pop("prompt_cache_options") == {"mode": "explicit"} and generation in (pending or [])
    pending = [p for p in pending if p != generation]
    schema = body["text"]["format"]["name"]
    payload = json.loads(body["input"][1]["content"])
    if schema == "cg25_reasoner":
        assert CG25 and max_output >= 2048
        output = cg25_reasoner(body, payload)
    elif schema == "cg2_extraction":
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
        with LOCK:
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
    parser.add_argument("--cg25", action="store_true", help="Script the CGv2.5 Drex labels and Reasoner Contract answers from cg25_fixture_corpus.json")
    parser.add_argument("--delay", type=float)
    args = parser.parse_args()
    PLAYGROUND = args.playground
    CG25 = args.cg25
    DELAY = args.delay if args.delay is not None else (0.08 if PLAYGROUND or CG25 else 1.4)
    with ThreadingHTTPServer(("127.0.0.1", 15492), FixtureHandler) as server:
        server.serve_forever()
