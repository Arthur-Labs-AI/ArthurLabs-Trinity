import re, os, json
SB = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'
LB = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.pretty'
LIBS = {
    'Resistor_SMD:R_0603_1608Metric': (SB + '\\Resistor_SMD.pretty', 'R_0603_1608Metric'),
    'Resistor_SMD:R_0805_2012Metric': (SB + '\\Resistor_SMD.pretty', 'R_0805_2012Metric'),
    'Capacitor_SMD:C_0603_1608Metric': (SB + '\\Capacitor_SMD.pretty', 'C_0603_1608Metric'),
    'Capacitor_SMD:C_0805_2012Metric': (SB + '\\Capacitor_SMD.pretty', 'C_0805_2012Metric'),
    'Package_TO_SOT_SMD:SOT-23': (SB + '\\Package_TO_SOT_SMD.pretty', 'SOT-23'),
    'Package_TO_SOT_SMD:SOT-23-5': (SB + '\\Package_TO_SOT_SMD.pretty', 'SOT-23-5'),
    'Package_DFN_QFN:QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm': (SB + '\\Package_DFN_QFN.pretty', 'QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm'),
    'Package_QFP:TQFP-64_10x10mm_P0.5mm': (SB + '\\Package_QFP.pretty', 'TQFP-64_10x10mm_P0.5mm'),
    'RF_Module:Raytac_MDBT50Q': (SB + '\\RF_Module.pretty', 'Raytac_MDBT50Q'),
    'Connector_USB:USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal': (SB + '\\Connector_USB.pretty', 'USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal'),
    'Connector_JST:JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal': (SB + '\\Connector_JST.pretty', 'JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal'),
    'Connector_JST:JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal': (SB + '\\Connector_JST.pretty', 'JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal'),
    'Connector_PinHeader_1.27mm:PinHeader_2x05_P1.27mm_Vertical_SMD': (SB + '\\Connector_PinHeader_1.27mm.pretty', 'PinHeader_2x05_P1.27mm_Vertical_SMD'),
    'Inductor_SMD:L_1008_2520Metric': (SB + '\\Inductor_SMD.pretty', 'L_1008_2520Metric'),
    'ARTHUR:TPS63031_DSK_2.5x2.0mm_P0.5mm': (LB, 'TPS63031_DSK_2.5x2.0mm_P0.5mm'),
    'ARTHUR:TPD4E05U06_DQA_2x2mm_P0.5mm': (LB, 'TPD4E05U06_DQA_2x2mm_P0.5mm'),
    'ARTHUR:TP_SMD_1x1mm': (LB, 'TP_SMD_1x1mm'),
    'Connector_JST:JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical': (SB + '\\Connector_JST.pretty', 'JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical'),
    'Connector_JST:JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical': (SB + '\\Connector_JST.pretty', 'JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical'),
}
KEYS = ['fp_line', 'fp_rect', 'fp_poly', 'fp_circle', 'fp_arc']
OUT = {}
for libfp, (d, fp) in LIBS.items():
    t = open(os.path.join(d, fp + '.kicad_mod'), encoding='utf-8').read()
    items = []
    i = 0
    while True:
        best = None
        for k in KEYS:
            j = t.find('(' + k + '\n', i)
            if j < 0:
                j = t.find('(' + k + ' ', i)
            if j >= 0 and (best is None or j < best[0]):
                best = (j, k)
        if best is None:
            break
        j, k = best
        depth = 0
        kk = j
        instr = False
        while kk < len(t):
            c = t[kk]
            if c == '"':
                instr = not instr
            elif not instr:
                if c == '(':
                    depth += 1
                elif c == ')':
                    depth -= 1
                    if depth == 0:
                        break
            kk += 1
        items.append(t[j:kk + 1])
        i = kk + 1
    OUT[libfp] = items
    print(libfp.split(':')[1][:30], 'gfx items:', len(items))
json.dump(OUT, open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\gfx.json', 'w'))
print('gfx saved')
