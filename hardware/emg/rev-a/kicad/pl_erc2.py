import json, collections
import sys
fn = sys.argv[1]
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
            if v['type'] not in ('isolated_pin_label',):
                for i in v['items'][:4]:
                    print('WARN', v['type'], '|', i['description'])
print('errors:', e)
print('warnings:', dict(c))
