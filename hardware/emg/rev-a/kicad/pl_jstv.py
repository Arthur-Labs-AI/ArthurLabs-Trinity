import re, os, json
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
d = base + '\\Connector_JST.pretty'
for f in sorted(os.listdir(d)):
    if 'B2B-PH-K_1x02' in f or 'S2B-PH-SM4' in f:
        print(f)
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v3b-drc.json'))
for v in D.get('violations', []):
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    if (('C4004' in ds and 'L4001' in ds)) or ('C4002' in ds and 'U4001' in ds and 'short' in v.get('description', '')):
        print(v['severity'], v['type'], '|', v.get('description', '')[:80])
        for i in v.get('items', []):
            print('   ', i.get('description', '')[:70], i.get('pos'))
