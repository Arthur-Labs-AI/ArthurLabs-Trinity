"""Offline transport fixtures; these assertions make no model-quality claim."""
import csv
import json
import pathlib
import unittest
import cg2_ui_fixture as fixture


class PlaygroundFixtureTests(unittest.TestCase):
    def setUp(self):
        fixture.PLAYGROUND = True
        fixture.pending = None

    def tearDown(self):
        fixture.PLAYGROUND = False
        fixture.pending = None

    def test_real_corpus_extraction_preserves_exact_bilingual_quotes(self):
        corpus = pathlib.Path(__file__).resolve().parents[1] / "docs/architecture/cognitive-graph-v2/arthurlabs-playground.tsv"
        total = 0
        with corpus.open() as source:
            rows = list(csv.DictReader(source, delimiter="\t"))
        for row in rows:
            count = {"model": "gpt-6-luna", "input": [{"content": "instructions"},
                {"content": json.dumps({"title": row["title"], "body": row["body"]})}],
                "text": {"format": {"name": "cg2_extraction"}}}
            fixture.respond("/v1/responses/input_tokens", count)
            result = fixture.respond("/v1/responses", dict(count, store=False, service_tier="default",
                max_output_tokens=2048, prompt_cache_options={"mode": "explicit"}))
            output = json.loads(result["output"][0]["content"][0]["text"])
            self.assertEqual(output["status"], "complete")
            for claim in output["claims"]:
                self.assertIn(claim["anchors"][0]["quote"], row["body"])
            total += len(output["claims"])
        self.assertEqual(total, 82)

    def test_scripted_equivalent_and_distinct_pairs_are_separate(self):
        a = {"projection": {"statement": fixture.EN}}
        b = {"projection": {"statement": fixture.BG}}
        unrelated = {"projection": {"statement": "A separate proposition."}}
        self.assertEqual(fixture.reading(a, b)["link"], "equivalent_commitments")
        self.assertEqual(fixture.reading(a, unrelated)["link"], "distinct")
        output = fixture.respond("/v1/embeddings", {"model": "text-embedding-3-small",
            "dimensions": 1536, "input": [fixture.EN, "unrelated"]})
        self.assertTrue(all(len(item["embedding"]) == 1536 for item in output["data"]))
        self.assertNotEqual(output["data"][0]["embedding"], output["data"][1]["embedding"])



class Cg25FixtureTests(unittest.TestCase):
    def setUp(self):
        fixture.CG25 = True
        fixture.pending = None

    def tearDown(self):
        fixture.CG25 = False
        fixture.pending = None

    def test_corpus_relations_reference_real_ideas_and_cover_all_seven_kinds(self):
        titles = {idea["title"] for idea in fixture.CORPUS["ideas"]}
        bodies = [idea["body"] for idea in fixture.CORPUS["ideas"]]
        self.assertEqual(len(bodies), len(set(bodies)))
        for relation in fixture.CORPUS["relations"]:
            self.assertIn(relation["source"], titles)
            self.assertIn(relation["target"], titles)
        self.assertEqual(
            {r["kind"] for r in fixture.CORPUS["relations"]},
            {"duplicates", "extends", "depends_on", "contradicts", "derived_from", "supersedes", "supports"},
        )

    def test_embeddings_group_scripted_pairs_and_isolate_the_rest(self):
        by = {i["title"]: i["body"] for i in fixture.CORPUS["ideas"]}
        same = (fixture.cg25_vector(by["Standup time"]), fixture.cg25_vector(by["Daily meeting hour"]))
        self.assertEqual(same[0], same[1])
        self.assertNotEqual(fixture.cg25_vector(by["Standup time"]), fixture.cg25_vector(by["Tabs rule"]))
        self.assertEqual(sum(fixture.cg25_vector(by["Tabs rule"])), 1.0)

    def test_drex_labels_follow_the_script_and_orientation(self):
        by = {i["title"]: i["body"] for i in fixture.CORPUS["ideas"]}
        a, b = by["Retention policy"], by["Backup basics"]
        self.assertEqual(fixture.cg25_drex_choice(a, b), "extends_a_to_b")
        self.assertEqual(fixture.cg25_drex_choice(b, a), "extends_b_to_a")
        self.assertEqual(fixture.cg25_drex_choice(by["Tabs rule"], by["Spaces rule"]), "contradicts")
        self.assertEqual(fixture.cg25_drex_choice(by["Hosting costs"], by["Budget review"]), "no_relation")
        self.assertEqual(fixture.cg25_drex_choice(a, by["Tabs rule"]), "no_relation")

    def test_reasoner_answers_quote_exact_segments_and_orient_directed_kinds(self):
        by = {i["title"]: i["body"] for i in fixture.CORPUS["ideas"]}
        relation = {"properties": {"focus_status": {}, "partner_status": {}}}
        body = {"text": {"format": {"schema": {"properties": {"partners": {"items": {"properties": {"relations": {"items": relation}}}}}}}}}
        payload = {"focus": {"title": "t", "segments": [{"segment": 0, "text": by["Backup basics"]}]},
                   "partners": [{"partner": "P1", "title": "x", "segments": [{"segment": 0, "text": by["Retention policy"]}], "look_first": []},
                                {"partner": "P2", "title": "y", "segments": [{"segment": 0, "text": by["Tabs rule"]}], "look_first": []}]}
        out = fixture.cg25_reasoner(body, payload)
        first, second = out["partners"]
        self.assertEqual(first["relations"][0]["direction"], "partner_to_focus")
        self.assertEqual(first["relations"][0]["partner_quotes"][0]["quote"], by["Retention policy"])
        self.assertEqual(second["relations"], [])
        self.assertEqual(second["abstain"], "no_relation")


if __name__ == "__main__":
    unittest.main()
