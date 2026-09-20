import json, re
PADLIB = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\padlib.json'))
for lib in ['Connector_JST:JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal', 'Connector_JST:JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal', 'Package_DFN_QFN:QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm', 'Inductor_SMD:L_1008_2520Metric', 'RF_Module:Raytac_MDBT50Q']:
    print('=' * 15, lib.split(':')[1][:30])
    for pnum, blks in PADLIB[lib].items():
        for blk in blks:
            at = re.search(r'\(at\s+([^)]+)\)', blk)
            sz = re.search(r'\(size\s+([^\)]+)\)', blk)
            print('  pad', pnum, 'at', at.group(1) if at else '?', 'size', sz.group(1) if sz else '?')
