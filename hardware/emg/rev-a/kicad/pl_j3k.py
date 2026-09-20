import re
lines = open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\a2base.net', encoding='utf-8').read().splitlines()
cur = '?'
for i, l in enumerate(lines):
    m = re.match(r'\s*\(name (.+)\)', l)
    if m:
        cur = m.group(1)
    if '(ref "J3001"' in l and i + 1 < len(lines):
        m2 = re.search(r'\(pin "([^"]+)"', lines[i + 1])
        f = lines[i + 2].strip() if i + 2 < len(lines) else ''
        print(cur, '<= J3001 pin', m2.group(1) if m2 else '?', f)
print('--- stock MDBT50Q pads ---')
t = open(r'C:\Program Files\KiCad\10.0\share\kicad\footprints\RF_Module.pretty\Raytac_MDBT50Q.kicad_mod', encoding='utf-8').read()
for m in re.finditer(r'\(pad "?([^")\s]+)"? (smd|thru_hole|np_thru_hole|edge) [^\(]*\(at ([^\)]+)\)', t):
    print('pad', m.group(1), m.group(2), '@' + m.group(3))
