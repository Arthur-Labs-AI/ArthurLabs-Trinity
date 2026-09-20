import os
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
d = base + '\\Connector_JST.pretty'
for f in sorted(os.listdir(d)):
    if 'B3B' in f or 'S3B-PH-SM4' in f:
        print(f)
