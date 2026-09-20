import re, os
SB = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
LB = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.pretty'
want = [
    (SB + '\\Resistor_SMD.pretty', 'R_0603_1608Metric'),
    (SB + '\\Resistor_SMD.pretty', 'R_0805_2012Metric'),
    (SB + '\\Capacitor_SMD.pretty', 'C_0603_1608Metric'),
    (SB + '\\Capacitor_SMD.pretty', 'C_0805_2012Metric'),
    (SB + '\\Package_TO_SOT_SMD.pretty', 'SOT-23-5'),
    (SB + '\\Package_TO_SOT_SMD.pretty', 'SOT-23'),
    (SB + '\\Package_DFN_QFN.pretty', 'QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm'),
    (SB + '\\Package_QFP.pretty', 'TQFP-64_10x10mm_P0.5mm'),
    (SB + '\\Connector_JST.pretty', 'JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal'),
    (SB + '\\Connector_JST.pretty', 'JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal'),
    (SB + '\\Connector_USB.pretty', 'USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal'),
    (SB + '\\Connector_PinHeader_1.27mm.pretty', 'PinHeader_2x05_P1.27mm_Vertical_SMD'),
    (SB + '\\Inductor_SMD.pretty', 'L_1008_2520Metric'),
    (SB + '\\RF_Module.pretty', 'Raytac_MDBT50Q'),
    (LB, 'TPS63031_DSK_2.5x2.0mm_P0.5mm'),
    (LB, 'TPD4E05U06_DQA_2x2mm_P0.5mm'),
    (LB, 'TP_SMD_1x1mm'),
]
for d, fp in want:
    t = open(os.path.join(d, fp + '.kicad_mod'), encoding='utf-8').read()
    pts = []
    for m in re.finditer(r'\(start\s+(-?[\d.]+)\s+(-?[\d.]+)\)', t):
        pts.append((float(m.group(1)), float(m.group(2))))
    for m in re.finditer(r'\(end\s+(-?[\d.]+)\s+(-?[\d.]+)\)', t):
        pts.append((float(m.group(1)), float(m.group(2))))
    for m in re.finditer(r'\(xy\s+(-?[\d.]+)\s+(-?[\d.]+)\)', t):
        pts.append((float(m.group(1)), float(m.group(2))))
    for m in re.finditer(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)', t):
        pts.append((float(m.group(1)), float(m.group(2))))
    for m in re.finditer(r'\(size\s+(-?[\d.]+)\s+(-?[\d.]+)', t):
        pts.append((float(m.group(1)) / 2, float(m.group(2)) / 2))
        pts.append((-float(m.group(1)) / 2, -float(m.group(2)) / 2))
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    print(fp + ': X[' + str(round(min(xs), 2)) + ',' + str(round(max(xs), 2)) + '] Y[' + str(round(min(ys), 2)) + ',' + str(round(max(ys), 2)) + ']')
