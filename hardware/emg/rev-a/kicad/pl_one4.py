import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v5-drc.json'))
for v in D.get('violations', []):
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    if (('R104' in ds and 'C6002' in ds) or ('R403' in ds and 'U906' in ds)) and 'short' in v.get('description', ''):
        print(v['severity'], v['type'], '|', v.get('description', '')[:80])
        for i in v.get('items', []):
            print('   ', i.get('description', '')[:70], i.get('pos'))
