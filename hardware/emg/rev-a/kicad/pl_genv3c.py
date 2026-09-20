import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_genv2 as G3
import pl_genv3b as GB
import pl_v2d as VD
import re
def fp_v3(ref, libfp, val, x, y, rot, layer, dnp):
    bottom = (layer == 'B.Cu')
    pin2net = G3.FULLEX.get(ref, {})
    silk = 'F.SilkS' if not bottom else 'B.SilkS'
    fab = 'F.Fab' if not bottom else 'B.Fab'
    L = []
    L.append('\t(footprint "%s"' % libfp)
    L.append('\t\t(version 20260206)')
    L.append('\t\t(generator "ARTHUR-placement")')
    L.append('\t\t(layer "%s")' % layer)
    L.append('\t\t(tstamp %s)' % GB.ts_of('fp' + ref))
    L.append('\t\t(at %.2f %.2f%s)' % (x, y, '' if rot == 0 else ' %s' % rot))
    L.append('\t\t(descr "placement rev A")')
    L.append('\t\t(property "Reference" "%s"' % ref)
    L.append('\t\t\t(at 0 -2.2 0)')
    L.append('\t\t\t(layer "%s")' % silk)
    L.append('\t\t\t(effects (font (size 0.8 0.8) (thickness 0.12))))')
    L.append('\t\t(property "Value" "%s"' % val)
    L.append('\t\t\t(at 0 2.2 0)')
    L.append('\t\t\t(layer "%s")' % fab)
    L.append('\t\t\t(hide yes)')
    L.append('\t\t\t(effects (font (size 0.8 0.8) (thickness 0.12))))')
    L.append('\t\t(property "Footprint" "%s"' % libfp)
    L.append('\t\t\t(at 0 0 0)')
    L.append('\t\t\t(hide yes)')
    L.append('\t\t\t(layer "%s")' % fab)
    L.append('\t\t\t(effects (font (size 1 1) (thickness 0.15))))')
    L.append('\t\t(attr smd%s)' % (' dnp' if dnp else ''))
    for gitem in G3.GFX[libfp]:
        g2 = gitem
        if bottom:
            g2 = VD.xform_num_block(g2, True)
            g2 = VD.swap_layers(g2)
        L.append('\t\t' + g2.replace('\n', '\n\t\t'))
    for pnum, blks in G3.PADLIB[libfp].items():
        for blk in blks:
            b2 = blk
            if bottom:
                b2 = VD.xform_num_block(b2, True)
                b2 = VD.swap_layers(b2)
            net = 'GND' if pnum == 'MP' else pin2net.get(pnum)
            if net is None:
                tag = ' (net 0 "")'
            else:
                c = G3.N2C.get(net)
                if c is None:
                    raise Exception('unknown net ' + str(net))
                tag = ' (net %s "%s")' % (c, net)
            b2 = re.sub(r'\(net\s+\d+\s+"[^"]*"\)', tag.strip(), b2, count=1)
            if '(net ' not in b2:
                b2 = b2[:-1] + tag + ')'
            L.append('\t\t' + b2.replace('\n', '\n\t\t'))
    L.append('\t\t(embedded_fonts no)')
    L.append('\t)')
    return '\n'.join(L)
print('v3c emit ok')
