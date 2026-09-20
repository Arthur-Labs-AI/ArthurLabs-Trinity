import json, collections
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pl-drc.json'))
bytype = collections.defaultdict(list)
for v in D.get('violations', []):
    bytype[(v.get('severity'), v.get('type'))].append(v)
for (sev, typ), vs in sorted(bytype.items()):
    print('=' * 20, sev, typ, len(vs))
    for v in vs[:12]:
        items = '; '.join(i.get('description', '')[:90] for i in v.get('items', [])[:3])
        print('  -', v.get('description', '')[:130])
        print('    ', items[:200])
