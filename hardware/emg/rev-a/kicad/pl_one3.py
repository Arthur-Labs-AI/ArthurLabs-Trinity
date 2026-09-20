import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v3b-drc.json'))
for v in D.get('violations', []):
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    if ('J2001' in ds and ('C4001' in ds or 'C2001' in ds or 'U4001' in ds)) or ('J101' in ds and 'R101' in ds and 'short' in v.get('description', '')):
        print(v['severity'], v['type'], '|', v.get('description', '')[:80])
        for i in v.get('items', []):
            print('   ', i.get('description', '')[:70], i.get('pos'))
