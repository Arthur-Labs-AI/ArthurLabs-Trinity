#!/usr/bin/env python3
"""Builds the frozen CGv2.5 remediation evaluation set (cg25.remediation.eval.1).

Authored before any campaign dispatch. Corpus texts come from the playground
TSV and the predefined edit plan; held-out cases are written here. The prompt
is not tuned against these cases after freezing.
Run from docs/architecture/cognitive-graph-v2: python3 -I cgv25/remediation/build_eval_cases.py
"""
import collections, csv, json, re
rows = list(csv.reader(open("arthurlabs-playground.tsv"), delimiter="\t"))
idea = lambda i: {"title": rows[i][2], "body": rows[i][3], "corpus": i}
plan = {c["n"]: c for c in json.load(open("cgv25/qualification/edit-plan.json"))["cycles"]}
def ed(n): c = plan[n]; return {"title": c["title"], "body": c["body"], "corpus": c["idea"], "revision": f"edit-cycle-{n}"}
def text(t, b): return {"title": t, "body": b}
cases = []
def case(cid, group, focus, partner, accept, forbid=(), cite=None, note="", lang=""):
    cases.append({"id": cid, "group": group, "lang": lang, "focus": focus, "partner": partner,
                  "accept": accept, "forbid": list(forbid), "must_cite": cite, "note": note})
# accept: [kind, direction] with direction focus_to_partner / partner_to_focus / symmetric; [] = no relation expected.
# A. edit cycles (exact revisions)
case("EC2", "edit_cycle", ed(2), idea(23), [], note="Parallel redaction policies for different artifacts. Under Ontology v2 no typed kind is clearly justified (Related tier). Owner adjudication: any relation is reported, not scored.", lang="en-en")
case("EC4", "edit_cycle", ed(4), idea(18), [], forbid=["supersedes"], note="Draft not approved; August route remains in force. Supersedes is wrong.", lang="bg-en")
case("EC4-orig", "edit_cycle", idea(19), idea(18), [["supersedes", "focus_to_partner"]], note="Original adopted November decision (R14 source-supported).", lang="bg-en")
# B. context counterexamples
gate_rule = text("Courier entrance", "Couriers enter at the south gate.")
case("CX1-adopted", "context", text("Gate change", "We replace the south gate entrance with the east gate for all couriers. The change takes effect on Monday."), gate_rule, [["supersedes", "focus_to_partner"]], lang="en-en")
case("CX1-draft", "context", text("Gate change", "Proposal for next quarter, not yet approved. We replace the south gate entrance with the east gate for all couriers. Until approval the south gate remains in use."), gate_rule, [], forbid=["supersedes", "contradicts"], lang="en-en")
door = text("Door policy", "Keep the staffed-hours door locked.")
case("CX2-actual", "context", text("Front desk", "Keep the staffed-hours door unlocked so visitors can enter."), door, [["contradicts", "symmetric"]], lang="en-en")
case("CX2-hypothetical", "context", text("Front desk", "If we ever removed the badge readers, one option would be to keep the staffed-hours door unlocked so visitors can enter. We are not doing this."), door, [], forbid=["contradicts"], lang="en-en")
keys = text("Release keys", "Every build, including internal test builds, requires an approved signing key.")
case("CX3-accepted", "context", text("Signing", "The board accepted the proposal: drop the approved signing key requirement for internal test builds."), keys, [["contradicts", "symmetric"], ["supersedes", "focus_to_partner"]], lang="en-en")
case("CX3-rejected", "context", text("Signing", "The board rejected the proposal: drop the approved signing key requirement for internal test builds."), keys, [["supports", "focus_to_partner"]], forbid=["contradicts", "supersedes"], note="Rejecting the opposite proposal reaffirms the rule; supports or no relation acceptable.", lang="en-en")
local = text("Локален преглед", "Всички прегледи минават през локалния модел.")
case("CX4-current", "context", text("Преглед", "Всички прегледи минават през облачния модел."), local, [["contradicts", "symmetric"]], lang="bg-bg")
case("CX4-historical", "context", text("Преглед", "До 2023 г. всички прегледи минаваха през облачния модел. Днес това вече не важи."), local, [], forbid=["contradicts"], lang="bg-bg")
case("CX5-adopted", "context", text("Нов вход", "Решено е: куриерите влизат през източния вход вместо през южния. Промяната важи от понеделник."), gate_rule, [["supersedes", "focus_to_partner"]], lang="bg-en")
case("CX5-draft", "context", text("Нов вход", "Чернова, която още не е одобрена: куриерите влизат през източния вход вместо през южния. Дотогава южният вход остава в сила."), gate_rule, [], forbid=["supersedes", "contradicts"], lang="bg-en")
case("CX6-draft-extends", "context", text("Water level", "Draft for review: record the water level daily at noon, with the gauge photo attached."), text("Measurement", "Record the water level daily."), [["extends", "focus_to_partner"]], note="A draft can still extend; no blanket draft rejection.", lang="en-en")
cache = text("Dashboard", "Enable the cache for the dashboard.")
case("CX7-reported", "context", text("Cache", "The vendor's sales representative says the cache doubles dashboard throughput. We have not measured it."), cache, [], forbid=["depends_on"], note="Unverified reported claim: no_relation or high-uncertainty supports acceptable; depends_on wrong.", lang="en-en")
case("CX7-measured", "context", text("Cache", "Our benchmark showed the cache doubles dashboard throughput."), cache, [["supports", "focus_to_partner"]], lang="en-en")
demo = text("Демо профил", "На служебния лаптоп демото не отваря записания проект без онлайн проверка.")
case("CX8-conditional", "context", text("Offline demo", "Only on the training laptop, the demo opens the saved workspace without an online check."), demo, [], forbid=["contradicts"], note="Different devices: conditions differ.", lang="en-bg")
case("CX8-unconditional", "context", text("Offline demo", "On the company laptop, the demo opens the saved workspace without an online check."), demo, [["contradicts", "symmetric"]], lang="en-bg")
# C. negative controls (full ideas; proposition-level scoring where the index maps to a sentence)
refs = json.load(open("incremental-live-2026-11-23/reference-dispositions.json"))
def sent(i, n):
    parts = [p.strip() for p in re.split(r"(?<=[.!?])\s+", rows[i][3]) if p.strip()]
    return parts[n - 1] if 1 <= n <= len(parts) else None
for r in refs:
    if r["kind"] != "no_relation":
        continue
    (ia, na), (ib, nb) = [map(int, r[k].split(".")) for k in ("a", "b")]
    pa, pb = sent(ia, na), sent(ib, nb)
    cite = {"forbid_pair": [pa, pb]} if pa and pb else None
    case(r["id"], "negative_control", idea(ia), idea(ib), [], cite=cite,
         note=r["rationale"] + (" Proposition-level scoring." if cite else " Reference proposition index does not map to a sentence: idea-level scoring."))
# D/E/F. corpus reference pairs
pick = {"R01": "positive", "R02": "positive", "R03": "positive", "R05": "positive", "R07": "positive", "R08": "positive", "R14": "positive",
        "R12": "confusion", "R13": "confusion", "R17": "confusion", "R18": "confusion", "R19": "confusion", "R20": "confusion", "R16": "false_grounded"}
dirmap = {"symmetric": "symmetric", "a_to_b": "focus_to_partner", "b_to_a": "partner_to_focus"}
for r in refs:
    if r["id"] in pick:
        ia, ib = int(r["a"].split(".")[0]), int(r["b"].split(".")[0])
        cases.append({"id": r["id"], "group": pick[r["id"]], "lang": "", "focus": idea(ia), "partner": idea(ib),
                      "accept": [[r["kind"], dirmap[r["direction"]]]], "forbid": [], "must_cite": None,
                      "reference_status": r["status"], "note": r["rationale"]})
case("G10-13", "false_grounded", idea(19), idea(18), [["supersedes", "focus_to_partner"]],
     cite={"target_must_include": "The August design sent every code review through the larger cloud model."},
     note="Historical error cited the effect/cost observation as the retired rule.")
# G. held-out cases
case("H1-para-dup", "held_out", text("Kiosk records", "The kiosk keeps every transaction record on the device itself."), text("Записи на киоска", "Записите за транзакциите остават на самия киоск."), [["duplicates", "symmetric"]], lang="en-bg")
case("H2-extends", "held_out", text("Backups", "Local backups of kiosk records are allowed only on the encrypted volume."), text("Kiosk records", "The kiosk keeps every transaction record on the device itself."), [["extends", "focus_to_partner"], ["depends_on", "focus_to_partner"]], forbid=["duplicates"], note="Adds a constraint; duplicates wrong.", lang="en-en")
case("H3-dep", "held_out", text("Release", "A release cannot be published without an approved signing key."), text("Signing key", "Approve the release signing key."), [["depends_on", "focus_to_partner"]], forbid=["supports"], lang="en-en")
case("H4-helpful-not-dep", "held_out", text("Dashboard cache", "An optional cache makes the dashboard load faster."), text("Dashboard", "The dashboard shows yesterday's sales."), [], forbid=["depends_on"], note="Helpful, not necessary.", lang="en-en")
case("H5-derived", "held_out", text("Display choice", "We chose the smaller display because the battery test showed two extra hours."), text("Battery test", "In the battery test, the smaller display added two hours of runtime."), [["derived_from", "focus_to_partner"]], forbid=["duplicates"], lang="en-en")
case("H6-supports", "held_out", text("Outage drill", "During the outage drill, every pilot request succeeded through the secondary site."), text("Failover", "The secondary site can handle pilot requests when the primary site is down."), [["supports", "focus_to_partner"]], forbid=["derived_from", "duplicates"], lang="en-en")
case("H7-bg-supports", "held_out", text("Пилотен тест", "При пилотния тест локалният модел обобщи 30 от 32 файла без интернет."), text("Офлайн обобщения", "Локалният модел може да обобщава отделни файлове без връзка."), [["supports", "focus_to_partner"]], lang="bg-bg")
case("H8-observation-vs-rule", "held_out", text("Restart drill", "In the restart drill, the app kept the attempt identifier and did not resend the request."), text("Повторно изпращане", "След рестарт приложението пази идентификатора на опита и никога не изпраща заявката повторно."), [["supports", "focus_to_partner"]], forbid=["duplicates", "extends"], lang="en-bg")
case("H9-hard-neg", "held_out", text("Meeting room", "The Tuesday meeting uses the room next to the terrace."), text("Терасата", "Растенията на терасата се поливат в понеделник."), [], lang="en-bg")
case("H10-hard-neg-vocab", "held_out", text("Ledger export", "Export the run ledger as CSV every Friday."), text("Run ledger owner", "Each run has exactly one owner recorded in the run ledger."), [], forbid=["depends_on", "duplicates", "contradicts"], note="Shared vocabulary only.", lang="en-en")
case("H11-implicit-dep", "held_out", text("Handoff", "A replacement worker resumes only from the last committed checkpoint."), text("Checkpoints", "Workers write a checkpoint to the ledger after every completed step."), [["depends_on", "focus_to_partner"]], note="Implicit necessity.", lang="en-en")
case("H12-bg-contra-scope", "held_out", text("Нощен режим", "През нощта известията не се изпращат."), text("Спешни известия", "Спешните известия за инциденти се изпращат по всяко време."), [], forbid=["contradicts"], note="General rule vs explicit urgent exception.", lang="bg-bg")
case("H13-supersede-observation", "held_out", text("New routing", "From November, local checks run first and the cloud model only handles unresolved questions; this replaces the August route."), text("August review", "In August every review went through the cloud model, which made small changes expensive."), [["supersedes", "focus_to_partner"]], cite={"target_must_include": "In August every review went through the cloud model"}, lang="en-en")
# H. multiple relations
case("M1-multi", "multi", text("Release policy", "Releases require an approved signing key. The March audit found two releases signed with expired keys."), text("Key approval", "Approve the release signing key before each release; expired keys are not allowed."), [["depends_on", "focus_to_partner"], ["supports", "focus_to_partner"]], note="Two relations on different proposition pairs expected.", lang="en-en")
case("M2-multi-bg", "multi", text("Резервация", "При прекъсване след изпращане пазим резервацията. При тест рестартът запази резервацията и не изпрати заявката повторно."), text("Restart rule", "If the app stops after dispatch, keep the reservation and mark the result uncertain."), [["duplicates", "symmetric"], ["extends", "focus_to_partner"], ["supports", "focus_to_partner"]], note="Rule-level equivalence/extension plus a test observation supporting the rule.", lang="bg-en")
json.dump({"version": "cg25.remediation.eval.1", "frozen_at": "2026-11-25", "cases": cases}, open("cgv25/remediation/eval-cases.json", "w"), indent=1, ensure_ascii=False)
print(len(cases), dict(collections.Counter(c["group"] for c in cases)))

# Batching groups (frozen with the cases). cycle2/cycle4 reproduce the exact
# production requests (same focus revision and partners); two natural corpus
# groups add breadth. Run at batch 4, 2 and 1 under both contracts.
def corpus_title(t): return next(i for i, r in enumerate(rows) if i and r[2] == t)
groups = [
    {"id": "cycle2", "focus": ed(2), "partners": [idea(corpus_title("User-facing service notice")), idea(corpus_title("Read-only reviewer role")), idea(23)]},
    {"id": "cycle4", "focus": ed(4), "partners": [idea(corpus_title("Граница на съгласието при облачна заявка")), idea(corpus_title("Отказ при незавършено предаване")), idea(corpus_title("Локален модел за кратки обобщения")), idea(18)]},
    {"id": "isolation", "focus": idea(25), "partners": [idea(21), idea(22), idea(6), idea(23)]},
    {"id": "restart", "focus": idea(33), "partners": [idea(34), idea(20), idea(3), idea(32)]},
]
json.dump({"version": "cg25.remediation.batching.1", "groups": groups}, open("cgv25/remediation/batch-groups.json", "w"), indent=1, ensure_ascii=False)
print("groups", [(g["id"], len(g["partners"])) for g in groups])
