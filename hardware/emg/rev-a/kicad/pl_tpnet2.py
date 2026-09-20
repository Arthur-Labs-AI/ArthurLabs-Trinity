import re, sys
fn = sys.argv[1]
lines = open(fn, encoding='utf-8').read().splitlines()
cur = '?'
for i, l in enumerate(lines):
    m = re.match(r'\s*\(name (.+)\)', l)
    if m:
        cur = m.group(1)
    if '(ref "TP1' in l or '(ref "TP2' in l or '(ref "TP4' in l or '(ref "TP6' in l:
        print(cur, '<=', l.strip(), lines[i + 1].strip() if i + 1 < len(lines) else '')
