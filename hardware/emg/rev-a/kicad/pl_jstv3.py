import re
t = open(r'C:\Program Files\KiCad\10.0\share\kicad\footprints\Connector_JST.pretty\JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical.kicad_mod', encoding='utf-8').read()
for m in re.finditer(r'\(pad "?([^")\s]+)"? ([a-z_]+)', t):
    blk = t[m.start():m.start() + 400]
    at = re.search(r'\(at\s+([^\)]+)\)', blk)
    sz = re.search(r'\(size\s+([^\)]+)\)', blk)
    print('pad', m.group(1), m.group(2), 'at', at.group(1) if at else '?', 'size', sz.group(1) if sz else '?')
