import re
t = open(r'C:\Program Files\KiCad\10.0\share\kicad\footprints\RF_Module.pretty\Raytac_MDBT50Q.kicad_mod', encoding='utf-8').read()
print('descr:', re.search(r'\(descr "([^"]*)"\)', t).group(1)[:400])
for kind in ['fp_rect', 'fp_line', 'fp_text', 'fp_circle', 'fp_poly']:
    print('--- ' + kind + ' ---')
    for m in re.finditer(r'\(' + kind + r' .*?\(uuid [^)]+\)', t):
        print(m.group(0)[:220])
