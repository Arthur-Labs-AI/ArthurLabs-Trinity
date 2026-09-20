import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\close-drc.json'))
shown = 0
for v in D.get('violations', []):
    if v.get('type') != 'shorting_items':
        continue
    ds = '; '.join(i.get('description', '') for i in v.get('items', [])[:2])
    if ('R301' in ds and 'U6001' in ds) or ('R201' in ds and 'U6001' in ds) or ('R302' in ds and 'U6001' in ds and shown < 8):
        print(v.get('description', '')[:70])
        for i in v.get('items', [])[:2]:
            print('   ', i.get('description', '')[:64], i.get('pos'))
        shown += 1
        if shown >= 8:
            break
