import os
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
for lib, pat in [('Package_DFN_QFN', 'DFN-10'), ('Connector_PinHeader_1.27mm', '2x05'), ('TestPoint', 'SMD'), ('Connector_JST', 'PH_S2B'), ('Connector_JST', 'PH_S3B')]:
    d = base + '\\' + lib + '.pretty'
    hits = [f for f in sorted(os.listdir(d)) if pat in f]
    print('--- ' + lib + ' /' + pat + ' ---')
    for f in hits[:20]:
        print('  ' + f)
