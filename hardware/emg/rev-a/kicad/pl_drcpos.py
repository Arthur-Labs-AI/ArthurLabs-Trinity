import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pl-drc.json'))
for v in D.get('violations', []):
    if v.get('type') in ('copper_edge_clearance', 'clearance', 'shorting_items'):
        ds = '; '.join(i.get('description', '')[:60] for i in v.get('items', [])[:2])
        if 'R301' in ds or 'U6001' in ds or 'R102' in ds or 'D201' in ds:
            print(v['severity'], v['type'], '|', v.get('description', '')[:100])
            for i in v.get('items', []):
                print('   ', i.get('description', '')[:80], i.get('pos'))
