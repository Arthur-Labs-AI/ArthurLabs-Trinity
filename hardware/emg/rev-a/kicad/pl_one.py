import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\v3b-drc.json'))
for v in D.get('violations', []):
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    if ('C6007' in ds and 'U904' in ds) or ('C608B' in ds) or ('U906' in ds and 'C6008' in ds) or ('U901' in ds and 'TP608' in ds):
        print(v['severity'], v['type'], '|', v.get('description', '')[:80])
        for i in v.get('items', []):
            print('   ', i.get('description', '')[:70], i.get('pos'))
