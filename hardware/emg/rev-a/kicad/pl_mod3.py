import re
t = open(r'C:\Program Files\KiCad\10.0\share\kicad\footprints\RF_Module.pretty\Raytac_MDBT50Q.kicad_mod', encoding='utf-8').read()
for m in re.finditer(r'\(fp_line \(start ([^\)]+)\) \(end ([^\)]+)\) \(layer ([^)]+)\)', t):
    print('line', m.group(1), '->', m.group(2), m.group(3))
for m in re.finditer(r'\(fp_poly \(pts ([^U]+)\(layer ([^)]+)\)', t):
    print('poly pts:', m.group(1)[:200], m.group(2))
for m in re.finditer(r'\(fp_text (user|reference|value) ([^\(]*\(at [^\)]+\))', t):
    print('text', m.group(1), m.group(2)[:80])
for m in re.finditer(r'\(model ([^\s]+)', t):
    print('model:', m.group(1))
