import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_f1 as F1
import pl_f2 as F2
def fp_emit(ref, libfp, val, x, y, rot, layer, dnp):
    pin2net = F1.FULLEX.get(ref, {})
    silk = 'F.SilkS' if layer == 'F.Cu' else 'B.SilkS'
    fab = 'F.Fab' if layer == 'F.Cu' else 'B.Fab'
    L = []
    L.append('\t(footprint "%s"' % libfp)
    L.append('\t\t(version 20260206)')
    L.append('\t\t(generator "ARTHUR-placement")')
    L.append('\t\t(layer "%s")' % layer)
    L.append('\t\t(tstamp %s)' % F1.ts_of('fp' + ref))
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
    for pnum, blks in F1.PADLIB[libfp].items():
        for blk in blks:
            net = pin2net.get(pnum)
            L.append(F2.xpad(blk, x, y, rot, net))
    L.append('\t\t(embedded_fonts no)')
    L.append('\t)')
    return '\n'.join(L)
print('f4 emit ok')
