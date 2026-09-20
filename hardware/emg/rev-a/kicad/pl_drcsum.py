import json, collections
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pl-drc.json'))
print('top keys:', list(D.keys()))
c = collections.Counter()
sev = collections.Counter()
for v in D.get('violations', []):
    c[v.get('type')] += 1
    sev[v.get('severity')] += 1
print('VIOLATIONS by type:')
for k, n in c.most_common():
    print(' ', n, k)
print('severity:', dict(sev))
uc = D.get('unconnected_items', [])
print('unconnected items:', len(uc))
