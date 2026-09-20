import re, os
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
want = [
    ('Resistor_SMD', 'R_0603_1608Metric'),
    ('Resistor_SMD', 'R_0805_2012Metric'),
    ('Capacitor_SMD', 'C_0603_1608Metric'),
    ('Capacitor_SMD', 'C_0805_2012Metric'),
    ('Package_TO_SOT_SMD', 'SOT-23'),
    ('Package_TO_SOT_SMD', 'SOT-23-5'),
    ('Package_DFN_QFN', 'QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm'),
    ('Package_QFP', 'TQFP-64_10x10mm_P0.5mm'),
    ('Connector_JST', 'JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal'),
    ('Connector_JST', 'JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal'),
    ('Connector_JST', 'JST_PH_S3B-PH-SM4-TB_1x03_P2.00mm_Horizontal'),
    ('Connector_PinHeader_1.27mm', 'PinHeader_2x05_P1.27mm_Vertical_SMD'),
    ('Inductor_SMD', 'L_1008_2520Metric'),
    ('Connector_USB', 'USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal'),
]
for lib, fp in want:
    t = open(os.path.join(base, lib + '.pretty', fp + '.kicad_mod'), encoding='utf-8').read()
    pads = re.findall(r'\(pad "?([^")\s]+)"? (smd|thru_hole|np_thru_hole)', t)
    print(lib + ':' + fp + ' -> ' + str([p[0] for p in pads]))
