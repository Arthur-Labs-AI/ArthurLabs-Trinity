import json, collections, sys
D = json.load(open(sys.argv[1]))
want = sys.argv[2].split(',') if len(sys.argv) > 2 else ['shorting_items', 'courtyards_overlap', 'items_not_allowed', 'pth_inside_courtyard', 'clearance', 'copper_edge_clearance']
for v in D.get('violations', []):
    if v.get('type') in want:
        ds = ' | '.join(i.get('description', '')[:70] for i in v.get('items', [])[:2])
        print(v['severity'], v['type'], '::', v.get('description', '')[:90], '<<', ds[:150])
