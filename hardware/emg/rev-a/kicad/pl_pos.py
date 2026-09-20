import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\place-drc.json'))
want = [('R104', 'C6002'), ('C6003', 'U6001'), ('R5001', 'C6005'), ('C2002', 'U2001'), ('L4001', 'Q3001'), ('R404', 'U7001'), ('C101', 'C6002'), ('C4002', 'J2001'), ('TP115', 'TP118'), ('C6001', 'TP611')]
for v in D.get('violations', []):
    if v.get('type') not in ('shorting_items', 'clearance'):
        continue
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    for a, b in want:
        if a in ds and b in ds:
            print(v['type'], '|', v.get('description', '')[:70])
            for i in v.get('items', [])[:2]:
                print('   ', i.get('description', '')[:64], i.get('pos'))
            want.remove((a, b))
            break
