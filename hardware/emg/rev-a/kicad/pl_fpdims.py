import re
base = r'C:\Program Files\KiCad\10.0\share\kicad\footprints'

def show(lib, fp, maxpads=70):
    t = open(base + '\\' + lib + '.pretty\\' + fp + '.kicad_mod', encoding='utf-8').read()
    print('=' * 30, lib + ':' + fp)
    desc = re.search(r'\(descr "([^"]*)"\)', t)
    print('descr:', desc.group(1)[:220] if desc else '?')
    tags = re.search(r'\(tags "([^"]*)"\)', t)
    print('tags:', tags.group(1)[:200] if tags else '?')
    pads = re.findall(r'\(pad "?([^")\s]+)', t)
    print('pad count:', len(pads), 'first:', pads[:20])
    for m in re.finditer(r'\(fp_rect .*?\(uuid [^)]+\)', t):
        print('rect:', m.group(0)[:160])
        break
    for m in re.finditer(r'\(fp_line .*?\(uuid [^)]+\)', t):
        print('line:', m.group(0)[:200])
        break

show('Package_DFN_QFN', 'QFN-16-1EP_3x3mm_P0.5mm_EP1.45x1.45mm')
show('Package_SON', 'Texas_DRX_WSON-10_2.5x2.5mm_P0.5mm')
show('RF_Module', 'Raytac_MDBT50Q')
show('Connector_USB', 'USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal')
