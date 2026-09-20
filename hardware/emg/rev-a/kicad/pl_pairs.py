import json, collections
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v3b-drc.json'))
for v in D.get('violations', []):
    if v.get('type') in ('shorting_items', 'clearance', 'courtyards_overlap', 'copper_edge_clearance', 'items_not_allowed', 'pth_inside_courtyard'):
        ds = ' ~ '.join(i.get('description', '')[:55] for i in v.get('items', [])[:2])
        print(v['severity'], v['type'], '::', v.get('description', '')[:80], '<<', ds[:130])
