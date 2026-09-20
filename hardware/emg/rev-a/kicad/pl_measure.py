import re, os
SB = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
LB = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.pretty'
want = [
    (SB + '\\Resistor_SMD.pretty', 'R_0603_1608Metric'),
    (SB + '\\Resistor_SMD.pretty', 'R_0805_2012Metric'),
    (SB + '\\Package_TO_SOT_SMD.pretty', 'SOT-23-5'),
    (SB + '\\Package_TO_SOT_SMD.pretty', 'SOT-23'),
    (SB + '\\Package_DFN_QFN.pretty', 'QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm'),
    (SB + '\\Package_QFP.pretty', 'TQFP-64_10x10mm_P0.5mm'),
    (SB + '\\Connector_JST.pretty', 'JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal'),
    (SB + '\\Connector_JST.pretty', 'JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal'),
    (SB + '\\Connector_USB.pretty', 'USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal'),
    (SB + '\\Connector_PinHeader_1.27mm.pretty', 'PinHeader_2x05_P1.27mm_Vertical_SMD'),
    (SB + '\\Inductor_SMD.pretty', 'L_1008_2520Metric'),
    (LB, 'TPS63031_DSK_2.5x2.0mm_P0.5mm'),
    (LB, 'TPD4E05U06_DQA_2x2mm_P0.5mm'),
    (LB, 'TP_SMD_1x1mm'),
]
for d, fp in want:
    t = open(os.path.join(d, fp + '.kicad_mod'), encoding='utf-8').read()
    xs, ys = [], []
    for m in re.finditer(r'\((?:fp_line|gr_line) \(start ([^\s]+) ([^\s]+)\) \(end ([^\s]+) ([^\s]+)\)[^L]*\(layer "([^"]+)"', t):
        xs += [float(m.group(1)), float(m.group(3))]
        ys += [float(m.group(2)), float(m.group(4))]
        last_layer = m.group(5)
    # courtyard only
    cxs, cys = [], []
    for m in re.finditer(r'\(fp_line \(start ([^\s]+) ([^\s]+)\) \(end ([^\s]+) ([^\s]+)\)(?:(?!\(layer).)*\(layer "F\.CrtYd"\)', t):
        cxs += [float(m.group(1)), float(m.group(3))]
        cys += [float(m.group(2)), float(m.group(4))]
    print(fp + ' ALLx[' + (str(min(xs)) + ',' + str(max(xs)) if xs else '?') + '] ALLy[' + (str(min(ys)) + ',' + str(max(ys)) if ys else '?') + '] CRTx[' + (str(min(cxs)) + ',' + str(max(cxs)) if cxs else 'NONE') + '] CRTy[' + (str(min(cys)) + ',' + str(max(cys)) if cys else 'NONE') + ']')
