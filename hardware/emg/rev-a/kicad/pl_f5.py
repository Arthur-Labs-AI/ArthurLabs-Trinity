import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_f1 as F1
import pl_f3 as F3
import pl_f4 as F4
import pl_rows_a as A
import pl_rows_b as B
O = [open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\head2.txt').read()]
for (r, fp, x, y, rot, flag) in A.ROWS_A + B.ROWS_B:
    layer = 'B.Cu' if r == 'J8001' else 'F.Cu'
    O.append(F4.fp_emit(r, fp, F1.VALOF.get(r, r), x, y, rot, layer, False))
for (r, x, y, rot, layer, dnp) in F1.EXTRA:
    import pl_core_d as CDD
    O.append(F4.fp_emit(r, CDD.EXTRA_FP[r], CDD.EXTRA_VAL[r], x, y, rot, layer, bool(dnp)))
O.append('\t(gr_rect (start 0 0) (end 45 30) (layer "Edge.Cuts") (width 0.1) (fill none) (tstamp %s))' % F1.ts_of('edge'))
def keepout(name, x1, y1, x2, y2):
    pts = '(pts (xy %.2f %.2f) (xy %.2f %.2f) (xy %.2f %.2f) (xy %.2f %.2f))' % (x1, y1, x2, y1, x2, y2, x1, y2)
    return '\t(zone (net 0) (net_name "") (locked no) (layer "F.Cu") (tstamp %s) (name "%s") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks not_allowed) (vias not_allowed) (pads not_allowed) (footprints not_allowed) (copperpour not_allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon %s))' % (F1.ts_of(name), name, pts)
O.append(keepout('ANT_KEEPOUT', 41.5, 9.0, 45.0, 21.0))
def grtext(txt, x, y, layer, size=1.0):
    return '\t(gr_text "%s" (at %.2f %.2f) (layer "%s") (tstamp %s) (effects (font (size %.2f %.2f) (thickness 0.15))))' % (txt, x, y, layer, F1.ts_of(txt + str(x)), size, size)
O.append(grtext('ARTHUR EMG Rev A - PLACEMENT REV A (no copper)', 22.5, 29.0, 'F.SilkS', 1.0))
O.append(grtext('ELECTRODE EDGE (CH1-CH4 + RLD)', 22.5, 29.6, 'Cmts.User', 0.8))
O.append(grtext('USB / POWER SIDE', 22.5, 0.6, 'Cmts.User', 0.8))
O.append(grtext('RF EDGE ->', 43.5, 28.0, 'Cmts.User', 0.8))
O.append(grtext('ANT KEEPOUT: no copper/components (Raytac -1MV2 TBD-verify)', 43.25, 8.4, 'Cmts.User', 0.6))
O.append(grtext('BATTERY 503040-class REGION, BOTTOM SIDE (TBD)', 22.5, 15.0, 'B.SilkS', 1.0))
O.append('\t(gr_rect (start 2 2) (end 43 28) (layer "Cmts.User") (width 0.1) (fill none) (tstamp %s))' % F1.ts_of('batrect'))
O.append(')')
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', 'w', encoding='utf-8').write('\n'.join(O) + '\n')
print('pcb complete', len(O))
