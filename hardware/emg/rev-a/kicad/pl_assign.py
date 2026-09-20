import re
ws = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA'
R6 = 'Resistor_SMD:R_0603_1608Metric'
R8 = 'Resistor_SMD:R_0805_2012Metric'
C6 = 'Capacitor_SMD:C_0603_1608Metric'
C8 = 'Capacitor_SMD:C_0805_2012Metric'
SOT23 = 'Package_TO_SOT_SMD:SOT-23'
FP = {
    'C2001': C8, 'C2002': C8, 'C2003': C8,
    'J2001': 'Connector_JST:JST_PH_S3B-PH-SM4-TB_1x03_P2.00mm_Horizontal',
    'R2001': R6, 'R2002': R6,
    'U2001': 'Package_DFN_QFN:QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm',
    'J3001': 'Connector_USB:USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal',
    'Q3001': SOT23,
    'R3001': R6, 'R3002': R6, 'R3003': R6, 'R3004': R6,
    'U3001': 'ARTHUR:TPD4E05U06_DQA_2x2mm_P0.5mm',
    'C4001': C8, 'C4002': C6, 'C4003': C8, 'C4004': C8, 'C4005': C6, 'C4006': C6,
    'L4001': 'Inductor_SMD:L_1008_2520Metric',
    'U4001': 'ARTHUR:TPS63031_DSK_2.5x2.0mm_P0.5mm',
    'U4002': 'Package_TO_SOT_SMD:SOT-23-5',
    'C5001': C6,
    'J5001': 'Connector_JST:JST_PH_S2B-PH-SM4-TB_1x02_P2.00mm_Horizontal',
    'R5001': R6, 'R5002': R8,
    'C6001': C8, 'C6002': C6, 'C6003': C8, 'C6004': C6, 'C6005': C6, 'C6006': C6, 'C6007': C8, 'C6008': C8,
    'U6001': 'Package_QFP:TQFP-64_10x10mm_P0.5mm',
    'C7001': C8, 'C7002': C6,
    'U7001': 'RF_Module:Raytac_MDBT50Q',
    'J8001': 'Connector_PinHeader_1.27mm:PinHeader_2x05_P1.27mm_Vertical_SMD',
}
for ch in ['1', '2', '3', '4']:
    FP['R' + ch + '01'] = R6
    FP['R' + ch + '02'] = R6
    FP['R' + ch + '03'] = R6
    FP['R' + ch + '04'] = R6
    FP['C' + ch + '01'] = C6
    FP['J' + ch + '01'] = 'Connector_JST:JST_PH_S2B-PH-SM4-TB_1x02_P2.00mm_Horizontal'
files = ['power_charging.kicad_sch', 'usb_c_interlock.kicad_sch', 'analog_power.kicad_sch', 'reference_vcm.kicad_sch', 'adc.kicad_sch', 'mcu_ble.kicad_sch', 'debug.kicad_sch', 'emg_channel.kicad_sch']
total = 0
missing = []
for f in files:
    p = ws + '\\' + f
    lines = open(p, encoding='utf-8').read().splitlines(keepends=True)
    # find top-level symbol block boundaries (lines starting with tab + '(symbol')
    bounds = [i for i, l in enumerate(lines) if l.startswith('\t(symbol')]
    bounds.append(len(lines))
    cur_ref = None
    for bi in range(len(bounds) - 1):
        seg = ''.join(lines[bounds[bi]:bounds[bi + 1]])
        m = re.search(r'\(property "Reference" "([^"]+)"', seg)
        if not m:
            continue
        ref = m.group(1)
        if ref in FP:
            pat = re.compile(r'(\(property "Footprint" ")(")')
            seg2, n = pat.subn(r'\1' + FP[ref] + r'\2', seg, count=1)
            if n == 1:
                lines[bounds[bi]:bounds[bi + 1]] = seg2.splitlines(keepends=True)
                total += 1
            else:
                missing.append(f + ':' + ref + '(fp-prop-nf)')
    # report refs in file lacking assignment
open('assign_report.txt', 'w').write('assigned=' + str(total) + '\nmissing=' + str(missing))
print('assigned:', total)
print('missing:', missing)
