import re
lines = open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\tp.net', encoding='utf-8').read().splitlines()
cur = '?'
for i, l in enumerate(lines):
    m = re.match(r'\s*\(name (.+)\)', l)
    if m:
        cur = m.group(1)
    if '(ref "TP' in l:
        print(cur, '<=', l.strip(), lines[i + 1].strip() if i + 1 < len(lines) else '')
