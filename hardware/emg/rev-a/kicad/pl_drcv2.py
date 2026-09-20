import json, collections, sys
D = json.load(open(sys.argv[1]))
c = collections.Counter()
sev = collections.Counter()
for v in D.get('violations', []):
    c[(v.get('severity'), v.get('type'))] += 1
for k in sorted(c):
    print(k, c[k])
print('unconnected:', len(D.get('unconnected_items', [])))
