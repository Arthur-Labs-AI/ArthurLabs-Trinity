import re
for fn in [r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_padlib.py', r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_gfx.py']:
    t = open(fn, encoding='utf-8').read()
    add2 = "    'Connector_JST:JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical': 1,\n    'Connector_JST:JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical': 1,\n"
    m = re.search(r"    'ARTHUR:TP_SMD_1x1mm'[^\n]*\n", t)
    print(fn.split(chr(92))[-1], 'TP line:', m.group(0)[:80] if m else None)
