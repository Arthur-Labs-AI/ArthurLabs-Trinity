#!/usr/bin/env python3
"""Phase 0c single-idea edit cycles through the real Arthur Studio GUI.

Drives the app with the accessibility helper (tools/arthur_gui_ax.swift) and
measures each cycle from read-only database polling. Owner-authorized paid
inference only. Usage:
  python3 -I phase0c_edit_cycles.py <ax binary> <pid> <profile dir> <project> <out.jsonl> [first-cycle]
"""
import json, re, sqlite3, subprocess, sys, time
from datetime import datetime, timezone

AX, PID, PROFILE, PROJECT, OUT = sys.argv[1:6]
FIRST = int(sys.argv[6]) if len(sys.argv) > 6 else 1
DB = f"file:{PROFILE}/arthur.db?mode=ro"

EDITS = [
    # (title, new body or None when the revision was already saved through the GUI, intent)
    ("Old default review path", None, "explicit replacement cue; expect supersedes from the November route"),
    ("Laptop pilot observations", "On six company laptops, the local model completed only 12 of 32 single-file summaries without a connection. Three multi-file summaries cut important context, so the pilot does not support making single-file summaries the initial offline feature.", "reverses the evidence; prior supports should be invalidated"),
    ("Cloud escalation consent", "Cloud inference is permitted only after the developer sees the intended provider and approves the source exposure. Workspace setup can remember a model choice, but it cannot authorize future cloud requests. Choosing a cloud model in settings is never consent on its own.", "adds an equivalence hook to the Bulgarian consent boundary"),
    ("Proof requirement for changing build rules", "Before publishing an automated change to a build rule, run the affected tests in the author's working tree and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.", "drops the clean-checkout requirement; clean-copy evidence should no longer support it"),
    ("Quiet hours for release notifications", "For the beta, send release notifications in the workspace’s local business hours. An urgent incident page follows the on-call schedule, which is a separate notification policy. Release notifications must not wake the on-call engineer.", "unrelated edit; expect no new relation"),
    # Cycle 6 is re-run on the fixed build with a second paraphrase; the first
    # paraphrase was saved before the driver fix and its run went unmeasured.
    ("Нов маршрут за преглед", "Ноемврийското решение замества августовския маршрут, при който всяка промяна минаваше през големия облачен модел. Сега първо се пускат локалните проверки, а облачният модел се използва само за нерешени въпроси след потвърждение.", "Bulgarian paraphrase; same relations should be re-established"),
    ("Студен старт на демонстрацията", "В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията. Това важи и ако бележките вече са кеширани. Без интернет демото не отваря запазено работно пространство.", "strengthens the conflict with the offline demo baseline"),
    ("Поддръжка на растенията в офиса", "Сукулентите край северния прозорец се поливат веднъж на три седмици. Ако почвата още е влажна, пропускаме поливането и проверяваме отново след няколко дни.", "unrelated Bulgarian edit; expect no new relation"),
    ("Смяна на достъпа по време на работа", "Преди агентът да използва кеширана препратка, проверяваме дали документът все още е в същия проект и дали достъпът е разрешен. Преместен файл не се отваря от стария работен процес. Проверката се повтаря при всяко използване, а не само при старт.", "refines the access rule"),
    ("Резултат от повторяемите проверки", "Пет от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и петте се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.", "changes counts; support should survive revalidation"),
]


def now():
    return datetime.now(timezone.utc)


def dump():
    out = subprocess.run([AX, PID, "dump"], capture_output=True, text=True).stdout
    return [line for line in out.splitlines() if re.match(r"^\d+ ", line)]


def find(pattern, lines=None):
    for line in lines or dump():
        if re.search(pattern, line):
            return int(line.split(" ", 1)[0])
    return None


def act(action, pattern, value=None, tries=8):
    for _ in range(tries):
        index = find(pattern)
        if index is not None:
            args = [AX, PID, action, str(index)] + ([value] if value is not None else [])
            result = subprocess.run(args, capture_output=True, text=True)
            if result.returncode == 0:
                return True
        time.sleep(0.5)
    raise RuntimeError(f"could not {action} {pattern}")


def q(sql, *args):
    c = sqlite3.connect(DB, uri=True, timeout=1)
    try:
        return c.execute(sql, args).fetchall()
    finally:
        c.close()


def counters(object_id):
    runs = "SELECT id FROM cg2_semantic_runs WHERE project_id=?"
    s1, s2 = q(f"SELECT sum(stage='one'),sum(stage='two') FROM cg2_semantic_requests WHERE run_id IN ({runs})", PROJECT)[0]
    p4 = q(f"SELECT count(*) FROM cg2_verification_attempts WHERE run_id IN ({runs})", PROJECT)[0][0]
    status = dict(q("SELECT json_extract(payload,'$.status'),count(*) FROM cg2_claim_relations WHERE project_id=? GROUP BY 1", PROJECT))
    deltas = q("SELECT count(*) FROM cg2_discovery_deltas WHERE project_id=?", PROJECT)[0][0]
    diag = {k: 0 for k in ("negative_cached", "provider_pairs_cached", "stale", "superseded", "retained", "stage_requests")}
    for (d,) in q("SELECT a.diagnostic FROM cg2_evolution_attempts a JOIN cg2_evolution_jobs j ON j.id=a.job_id WHERE j.project_id=? AND a.diagnostic IS NOT NULL", PROJECT):
        payload = json.loads(d)
        for k in diag:
            diag[k] += payload.get(k) or 0
    attempts = q("SELECT count(*) FROM cg2_evolution_attempts a JOIN cg2_evolution_jobs j ON j.id=a.job_id WHERE j.project_id=?", PROJECT)[0][0]
    return {"s1": s1 or 0, "s2": s2 or 0, "p4": p4, "relations_by_status": status, "deltas": deltas,
            "job_attempts": attempts, **diag}


def object_state(object_id):
    revision = q("SELECT current_revision_id FROM knowledge_objects WHERE id=?", object_id)[0][0]
    claims = q("SELECT count(*) FROM cg2_claim_projections WHERE object_id=? AND revision_id=? AND json_extract(payload,'$.status')='complete'", object_id, revision)[0][0]
    vectors = q("SELECT count(*) FROM cg2_embeddings WHERE object_id=? AND revision_id=? AND vector IS NOT NULL", object_id, revision)[0][0]
    return revision, claims, vectors


def new_relations(object_id, revision, since):
    rows = []
    for (p,) in q("SELECT payload FROM cg2_claim_relations WHERE project_id=?", PROJECT):
        r = json.loads(p)
        sides = [r["observation"]["input"][s]["snapshot"]["key"] for s in ("a", "b")]
        if any(k["object"] == object_id and k["revision"] == revision for k in sides) and r.get("created_at", "") >= since:
            rows.append({"kind": r["kind"], "direction": r["direction"], "status": r["status"], "reason": r["reason"],
                         "created_at": r["created_at"],
                         "other": [r["observation"]["input"][s]["snapshot"]["title"] for s in ("a", "b")]})
    return rows


def drained():
    running = q("SELECT count(*) FROM cg2_evolution_jobs WHERE project_id=? AND state='running'", PROJECT)[0][0]
    queued = q("SELECT count(*) FROM cg2_evolution_sources WHERE project_id=? AND generation>consumed", PROJECT)[0][0]
    return running == 0 and queued == 0


def run_cycle(n, title, body, intent):
    object_id = q("SELECT id FROM knowledge_objects WHERE project_id=? AND title=?", PROJECT, title)[0][0]
    if body is not None:
        act("press", r"AXButton \| Ideas \d+")
        time.sleep(1.5)
        act("press", r"AXCheckBox \| Idea " + re.escape(title))
        time.sleep(1.5)
        act("press", r"AXButton \| Revise \|")
        time.sleep(1.0)
        act("focus", r"AXTextArea \| Body \|")
        act("set", r"AXTextArea \| Body \|", body)
        time.sleep(0.5)
        if not any(body[:40] in line for line in dump()):
            raise RuntimeError("body value did not reach the editor")
        act("press", r"AXButton \| Save revision \|")
        time.sleep(1.5)
    saved = q("SELECT max(created_at) FROM thought_revisions WHERE object_id=?", object_id)[0][0]
    stored = q("SELECT body FROM knowledge_objects WHERE id=?", object_id)[0][0]
    if body is not None and stored != body:
        raise RuntimeError("revision was not stored")
    before = counters(object_id)
    act("press", r"AXButton \| Connections \|")
    time.sleep(1.5)
    act("press", r"AXButton \| Connect All \|")
    time.sleep(1.5)
    pressed = now()
    act("press", r"AXButton \| Run graph analysis \|")
    revision = object_state(object_id)[0]
    t_claims = t_vectors = t_relation = None
    quiet = 0
    started = time.time()
    while time.time() - started < 900:
        _, claims, vectors = object_state(object_id)
        elapsed = (now() - pressed).total_seconds()
        if claims and t_claims is None:
            t_claims = elapsed
        if vectors and t_vectors is None:
            t_vectors = elapsed
        if t_relation is None and new_relations(object_id, revision, pressed.isoformat().replace("+00:00", "Z")):
            t_relation = elapsed
        quiet = quiet + 1 if drained() and elapsed > 5 else 0
        if quiet >= 4:
            break
        time.sleep(0.5)
    done = (now() - pressed).total_seconds() - 1.5
    after = counters(object_id)
    rels = new_relations(object_id, revision, pressed.isoformat().replace("+00:00", "Z"))
    delta = {k: (after[k] - before[k]) for k in after if isinstance(after[k], int)}
    record = {
        "cycle": n, "title": title, "intent": intent, "edited_in_gui": body is not None, "revision_saved_at": saved,
        "run_pressed_at": pressed.isoformat(), "time_to_claims_s": t_claims, "time_to_related_ready_s": t_vectors,
        "time_to_first_new_relation_s": t_relation, "time_to_bounded_completion_s": round(done, 1),
        "provider_requests": {"drex": delta["s1"], "s2": delta["s2"], "p4": delta["p4"]},
        "reused_negative_decisions": delta["negative_cached"], "reused_verified_pairs": delta["provider_pairs_cached"],
        "stale_relations_invalidated": delta["stale"], "superseded": delta["superseded"], "retained": delta["retained"],
        "discovery_delta_rows": delta["deltas"], "job_attempts": delta["job_attempts"],
        "relations_before": before["relations_by_status"], "relations_after": after["relations_by_status"],
        "new_relations": rels,
    }
    with open(OUT, "a") as f:
        f.write(json.dumps(record, ensure_ascii=False) + "\n")
    print(json.dumps({k: record[k] for k in ("cycle", "title", "time_to_related_ready_s", "time_to_first_new_relation_s",
                                              "time_to_bounded_completion_s", "provider_requests", "stale_relations_invalidated")},
                     ensure_ascii=False), flush=True)


for n, (title, body, intent) in enumerate(EDITS, 1):
    if n >= FIRST:
        run_cycle(n, title, body, intent)
print("EDIT_CYCLES_DONE", flush=True)
