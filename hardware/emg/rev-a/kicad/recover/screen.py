import subprocess, json, re, sys, glob, os
from collections import Counter
os.chdir('/home/kaloyan/Projects/A.R.T.H.U.R/hardware/emg/rev-a/kicad')
base = open('recover/clean_base.kicad_pcb').read()
results = []
for em in sorted(glob.glob('emit_p1*.py')):
    src = open(em).read()
    # neutralize: point PCP at a scratch copy, run emit function by replacing file write target
    # emitter scripts hardcode PCP path; instead: copy base to ARTHUR... path? No - run in sandbox dir.
    # Simplest: create sandbox with base pcb at expected relative path.
    os.makedirs('recover/sb/ARTHUR_EMG_RevA', exist_ok=True)
    open('recover/sb/ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb','w').write(base)
    # rewrite emitter PCP to sandbox path
    mod = src.replace("'ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'", "'recover/sb/ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'")
    open('recover/sb/run.py','w').write(mod)
    p = subprocess.run(['python3','recover/sb/run.py'], capture_output=True, text=True)
    if p.returncode != 0:
        results.append((em, 'EMIT-FAIL', p.stderr[-200:]))
        continue
    s = open('recover/sb/ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb').read()
    nseg = s.count('(segment ')
    nvia = len(re.findall(r'\(via\s', s))
    open('recover/sb/board.kicad_pcb','w').write(s)
    p2 = subprocess.run(['kicad-cli','pcb','drc','--format','json','--output','recover/sb/out.json','recover/sb/board.kicad_pcb'], capture_output=True, text=True)
    try:
        d = json.load(open('recover/sb/out.json'))
    except Exception as e:
        results.append((em, 'DRC-FAIL', p2.stderr[-200:] or p2.stdout[-200:]))
        continue
    viol = d.get('violations', [])
    c = Counter(v.get('type') for v in viol)
    results.append((em, len(viol), c.get('shorting_items',0), c.get('tracks_crossing',0), c.get('clearance',0), nseg, nvia, len(d.get('unconnected_items',[]))))
for r in results:
    print(r)
