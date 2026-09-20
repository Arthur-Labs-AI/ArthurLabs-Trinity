import json, collections
fn = r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\tp-erc.json'
d = json.load(open(fn))
e = 0
c = collections.Counter()
for s in d['sheets']:
    for v in s['violations']:
        if v['severity'] == 'error':
            e += 1
            print('ERR', v['type'], '|', '; '.join(i['description'] for i in v['items'][:3]))
        else:
            c[v['type']] += 1
print('errors:', e)
print('warnings:', dict(c))
