import json, re
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v6-drc.json'))
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
side = {}
for p in t.split('(footprint "')[1:]:
    m = re.search(r'\(property "Reference" "([^"]+)"', p)
    a = re.search(r'\(layer "([^"]+)"\)', p)
    if m and a:
        side[m.group(1)] = a.group(1)
import collections
c = collections.Counter()
examples = collections.defaultdict(list)
for v in D.get('violations', []):
    if v.get('type') in ('shorting_items', 'clearance', 'solder_mask_bridge'):
        refs = []
        for i in v.get('items', [])[:2]:
            m = re.search(r'of (\S+) on', i.get('description', ''))
            refs.append(m.group(1) if m else '?')
        key = v.get('type') + ' ' + side.get(refs[0], '?') + '-' + side.get(refs[1], '?') if len(refs) == 2 else v.get('type')
        c[key] += 1
        if len(examples[key]) < 3:
            examples[key].append('; '.join(i.get('description', '')[:50] for i in v.get('items', [])[:2]))
for k in sorted(c):
    print(k, c[k])
    for e in examples[k]:
        print('   ', e)
