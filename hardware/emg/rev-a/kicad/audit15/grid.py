import subprocess, json, re, shutil, os
from collections import Counter
WS='/home/kaloyan/Projects/A.R.T.H.U.R/hardware/emg/rev-a/kicad'
rows=open(WS+'/pl_rows_a.py').read()
base204=14.70; base303=17.30  # current E3 state (R303 already +0.30)
results=[]
for dx204 in [-0.5,-0.25,0.0,0.25]:
    for dx303 in [-0.3,0.0,0.25,0.5]:
        x204=round(base204+dx204,2); x303=round(base303+dx303,2)
        s=rows
        o1="('R204', R6, 14.70, 19.30, 0, '')," if False else None
        # current file has R204 14.70? E3 kept R204 at 14.70, R303 at 17.30
        s=s.replace("'R204', R6, 14.70, 19.30, 0, ''),", f"'R204', R6, {x204:.2f}, 19.30, 0, ''),")
        s=s.replace("'R303', R6, 17.30, 20.40, 90, ''),", f"'R303', R6, {x303:.2f}, 20.40, 90, ''),")
        open(WS+'/pl_rows_a.py','w').write(s)
        subprocess.run(['python3','pl_place.py'],capture_output=True,cwd=WS)
        p=subprocess.run(['kicad-cli','pcb','drc','--format','json','--output','/tmp/grid.json',WS+'/ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'],capture_output=True,text=True)
        try:
            d=json.load(open('/tmp/grid.json'))
            c=Counter(v.get('type') for v in d.get('violations',[]))
            # corridor: R204pad2-east vs R303pad1-west
            gap=round((x303-0.475)-(x204+0.825+0.0)-0.0,3)  # pad coppers: R204p2 east=x204+0.825+0.4? use copper extents
            # copper: R204 rot0 pads hw 0.4: east=x204+0.825+0.4; R303 rot90 CW pads hw 0.475: west=x303-0.475
            gap=round((x303-0.475)-(x204+0.825+0.4),3)
            results.append((x204,x303,len(d.get('violations',[])),c.get('shorting_items',0),c.get('courtyards_overlap',0),c.get('clearance',0),gap))
        except Exception as e:
            results.append((x204,x303,'DRC-FAIL',str(e)[:80]))
# restore E3 rows
open(WS+'/pl_rows_a.py','w').write(rows)
subprocess.run(['python3','pl_place.py'],capture_output=True,cwd=WS)
for r in results: print(r)
