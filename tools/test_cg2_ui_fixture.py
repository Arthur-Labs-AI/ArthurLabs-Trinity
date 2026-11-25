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


if __name__ == "__main__":
    unittest.main()
