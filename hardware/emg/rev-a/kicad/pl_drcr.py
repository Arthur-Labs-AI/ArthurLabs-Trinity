import json, sys
D = json.load(open(sys.argv[1]))
for v in D.get('violations', []):
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    if 'R102' in ds or 'R301' in ds:
        print(v['severity'], v['type'], '|', v.get('description', '')[:90])
        for i in v.get('items', []):
            print('   ', i.get('description', '')[:70], i.get('pos'))
