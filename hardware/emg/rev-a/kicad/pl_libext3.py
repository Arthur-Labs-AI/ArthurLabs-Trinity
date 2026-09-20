for fn in [r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_padlib.py', r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_gfx.py']:
    t = open(fn, encoding='utf-8').read()
    old = "    'ARTHUR:TP_SMD_1x1mm': (LB, 'TP_SMD_1x1mm'),\n"
    new = old + "    'Connector_JST:JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical': (SB + '\\\\Connector_JST.pretty', 'JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical'),\n    'Connector_JST:JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical': (SB + '\\\\Connector_JST.pretty', 'JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical'),\n"
    assert old in t, fn
    t = t.replace(old, new)
    open(fn, 'w', encoding='utf-8').write(t)
    print('extended', fn.split(chr(92))[-1])
