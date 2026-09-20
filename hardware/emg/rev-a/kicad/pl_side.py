import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v5-drc.json'))
import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
# map ref -> side (B.Cu if instance layer B.Cu)
side = {}
for m in re.finditer(r'\(footprint "([^"]+)"\n\t\t\(version[^@]*?\(layer "([^"]+)"\)[^@]*?\(property "Reference" "([^"]+)"', t):
    side[m.group(3)] = m.group(2)
for v in D.get('violations', []):
    if v.get('type') == 'courtyards_overlap':
        refs = [i.get('description', '').split(' ')[1] for i in v.get('items', [])[:2]]
        print(' '.join(side.get(r, '?') + ':' + r for r in refs))
