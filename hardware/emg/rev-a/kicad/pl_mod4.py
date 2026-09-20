t = open(r'C:\Program Files\KiCad\10.0\share\kicad\footprints\RF_Module.pretty\Raytac_MDBT50Q.kicad_mod', encoding='utf-8').read()
import re
i = 0
for m in re.finditer(r'fp_line', t):
    s = t[m.start():m.start() + 400]
    print(s[:320].replace('\n', ' | '))
    print('---')
    i += 1
    if i > 20:
        break
