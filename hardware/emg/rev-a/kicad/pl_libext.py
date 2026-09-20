for fn in [r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_padlib.py', r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_gfx.py']:
    t = open(fn, encoding='utf-8').read()
    add = "    'Connector_JST:JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical': (SB + '\\\\Connector_JST.pretty', \n'JST_PH_B2B-PH-SM4-TB_1x02-1MP_P2.00mm_Vertical'),\n    'Connector_JST:JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical': (SB + '\\\\Connector_JST.pretty', \n'JST_PH_B3B-PH-SM4-TB_1x03-1MP_P2.00mm_Vertical'),\n"
    anchor = "    'Connector_JST:JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal': (SB + '\\\\Connector_JST.pretty', \n'JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal'),\n"
    assert anchor in t, fn
    t = t.replace(anchor, anchor + add)
    open(fn, 'w', encoding='utf-8').write(t)
    print('extended', fn.split(chr(92))[-1])
