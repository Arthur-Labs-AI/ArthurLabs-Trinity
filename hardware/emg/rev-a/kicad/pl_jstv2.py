import os
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
d = base + '\\Connector_JST.pretty'
for f in sorted(os.listdir(d)):
    if 'B2B-PH' in f or 'S2B-PH-SM4' in f:
        print(f)
