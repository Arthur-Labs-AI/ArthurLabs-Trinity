"""Cancel / kill qualification helper (owner-authorized). Read-only DB polling."""
import json, re, sqlite3, subprocess, sys, time
from datetime import datetime, timezone
AX, PID, PROFILE, PROJECT, MODE, TITLE, BODY, OUT = sys.argv[1:9]
DB = f"file:{PROFILE}/arthur.db?mode=ro"
def q(sql, *a):
    c = sqlite3.connect(DB, uri=True, timeout=1)
    try: return c.execute(sql, a).fetchall()
    finally: c.close()
def dump(): return subprocess.run([AX, PID, "dump"], capture_output=True, text=True).stdout.splitlines()
def act(action, pattern, value=None):
    for _ in range(10):
        for line in dump():
            if re.search(pattern, line):
                i = line.split(" ", 1)[0]
                if subprocess.run([AX, PID, action, i] + ([value] if value else []), capture_output=True).returncode == 0: return
        time.sleep(0.5)
    raise RuntimeError(pattern)
now = lambda: datetime.now(timezone.utc).isoformat()
act("press", r"AXButton \| Ideas \d+"); time.sleep(1.5)
act("press", r"AXCheckBox \| Idea " + re.escape(TITLE)); time.sleep(1.5)
act("press", r"AXButton \| Revise \|"); time.sleep(1)
act("focus", r"AXTextArea \| Body \|"); act("set", r"AXTextArea \| Body \|", BODY); time.sleep(0.5)
act("press", r"AXButton \| Save revision \|"); time.sleep(1.5)
assert q("SELECT body FROM knowledge_objects WHERE title=? AND project_id=?", TITLE, PROJECT)[0][0] == BODY
act("press", r"AXButton \| Connections \|"); time.sleep(1.5)
act("press", r"AXButton \| Connect All \|"); time.sleep(1.5)
started = now(); act("press", r"AXButton \| Run graph analysis \|")
rec = {"mode": MODE, "title": TITLE, "started_at": started}
t0 = time.time()
while time.time() - t0 < 120:
    inflight = q("SELECT count(*) FROM cg25_reasoner_requests WHERE project_id=? AND state='in_flight'", PROJECT)[0][0]
    drex = q("SELECT count(*) FROM cg2_semantic_requests WHERE state='in_flight'")[0][0]
    if inflight > 0:
        rec.update(trigger_at=now(), reasoner_in_flight=inflight, drex_in_flight=drex)
        break
    time.sleep(0.1)
else:
    rec["trigger"] = "no reasoner request in flight within 120 s"
if "trigger_at" in rec:
    if MODE == "cancel":
        act("press", r"AXButton \| Cancel analysis \|"); rec["cancel_pressed_at"] = now()
    else:
        subprocess.run(["kill", "-9", PID]); rec["killed_at"] = now()
open(OUT, "a").write(json.dumps(rec, ensure_ascii=False) + "\n"); print(json.dumps(rec, ensure_ascii=False))
