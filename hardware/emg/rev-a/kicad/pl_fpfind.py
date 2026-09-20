import os
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
for lib, pat in [('Package_DFN_QFN', 'QFN-16'), ('Package_SON', 'SON-10'), ('Package_SON', 'WSON-10'), ('Inductor_SMD', '2520'), ('Inductor_SMD', '1008'), ('Package_DFN_QFN', 'VDFN'), ('Connector', 'JST'), ('TestPoint', '')]:
    d = base + '\\' + lib + '.pretty'
    if not os.path.isdir(d):
        print('NODIR ' + lib)
        continue
    hits = [f for f in sorted(os.listdir(d)) if pat in f]
    print('--- ' + lib + ' /' + pat + ' (' + str(len(hits)) + ') ---')
    for f in hits[:25]:
        print('  ' + f)
print('--- MDBT50Q file head ---')
print(open(base + '\\RF_Module.pretty\\Raytac_MDBT50Q.kicad_mod', encoding='utf-8').read()[:1500])
