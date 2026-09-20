import os
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
want = [
    ('Resistor_SMD', 'R_0603_1608Metric'),
    ('Resistor_SMD', 'R_0805_2012Metric'),
    ('Capacitor_SMD', 'C_0603_1608Metric'),
    ('Capacitor_SMD', 'C_0805_2012Metric'),
    ('Package_TO_SOT_SMD', 'SOT-23'),
    ('Package_TO_SOT_SMD', 'SOT-23-5'),
    ('Package_DFN_QFN', 'VQFN-16_3x3mm_P0.5mm'),
    ('Package_SON', 'WSON-10_2x2mm_P0.5mm'),
    ('Package_QFP', 'TQFP-64_10x10mm_P0.5mm'),
    ('Inductor_SMD', 'L_2520_1008Metric'),
]
for lib, fp in want:
    p = os.path.join(base, lib + '.pretty', fp + '.kicad_mod')
    print(('OK  ' if os.path.exists(p) else 'MISS') + ' ' + lib + ':' + fp)
print('--- RF_Module (MDBT/Raytac/nRF) ---')
for f in sorted(os.listdir(base + r'\RF_Module.pretty')):
    if 'MDBT' in f or 'aytac' in f or '52840' in f or 'nRF' in f:
        print('  ' + f)
print('--- Connector_USB ---')
for f in sorted(os.listdir(base + r'\Connector_USB.pretty'))[:40]:
    print('  ' + f)
print('--- Connector_JST (3-pin) ---')
for f in sorted(os.listdir(base + r'\Connector_JST.pretty')):
    if 'PH' in f and ('3' in f or '02' in f):
        print('  ' + f)
print('--- PinHeader 1.27 (SWD) ---')
for f in sorted(os.listdir(base + r'\Connector_PinHeader_1.27mm.pretty')):
    print('  ' + f)
print('--- TestPoint ---')
for f in sorted(os.listdir(base + r'\TestPoint.pretty')):
    print('  ' + f)
