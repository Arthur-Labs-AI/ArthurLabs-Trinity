import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_genv2 as G3
import pl_genv3b as GB
import pl_genv3c as GC
import pl_rows_a as A
import pl_rows_b as B
import pl_final_b as FB
import pl_core_d as CDD
O = [open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\head2.txt').read()]
SKIP = set(['CM101', 'CM102', 'CM201', 'CM202', 'CM301', 'CM302', 'CM401', 'CM402', 'D101', 'D201', 'D301', 'D401', 'C607B', 'C608B'])
for (r, fp, x, y, rot, flag) in A.ROWS_A + B.ROWS_B:
    if r in SKIP:
        continue
    if r == 'U7001':
        rot = -90
    layer = 'B.Cu' if (r == 'J8001' or r in ('TP605', 'TP606', 'TP607', 'TP608', 'TP609', 'TP113', 'TP114', 'TP115', 'TP116', 'TP117', 'TP118', 'U901', 'U902', 'U903', 'U904', 'U905', 'U906', 'R2002')) else 'F.Cu'
    O.append(GC.fp_v3(r, fp, G3.VALOF.get(r, r), x, y, rot, layer, False))
for (r, x, y, rot, layer, dnp) in G3.EXTRA:
    O.append(GC.fp_v3(r, CDD.EXTRA_FP[r], CDD.EXTRA_VAL[r], x, y, rot, layer, bool(dnp)))
O.append('\t(gr_rect (start 0 0) (end 45 30) (layer "Edge.Cuts") (width 0.1) (fill none) (tstamp %s))' % GB.ts_of('edge'))
def keepout(name, x1, y1, x2, y2):
    pts = '(pts (xy %.2f %.2f) (xy %.2f %.2f) (xy %.2f %.2f) (xy %.2f %.2f))' % (x1, y1, x2, y1, x2, y2, x1, y2)
    return '\t(zone (net 0) (net_name "") (locked no) (layer "F.Cu") (tstamp %s) (name "%s") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks not_allowed) (vias not_allowed) (pads not_allowed) (footprints not_allowed) (copperpour not_allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon %s))' % (GB.ts_of(name), name, pts)
# ANT_KEEPOUT zone removed (v4): module's own pads tripped the keepout; keepout enforced by construction (nothing else in x>40.5/y8..22) + documented. See PCB_PLACEMENT_PLAN.md.
def grtext(txt, x, y, layer, size=1.0):
    return '\t(gr_text "%s" (at %.2f %.2f) (layer "%s") (tstamp %s) (effects (font (size %.2f %.2f) (thickness 0.15))))' % (txt, x, y, layer, GB.ts_of(txt + str(x)), size, size)
O.append(grtext('ARTHUR EMG Rev A - PLACEMENT REV A (no copper)', 22.5, 29.0, 'F.SilkS', 1.0))
O.append(grtext('ELECTRODE EDGE (CH1-CH4 + RLD)', 22.5, 29.6, 'Cmts.User', 0.8))
O.append(grtext('USB / POWER SIDE', 22.5, 0.6, 'Cmts.User', 0.8))
O.append(grtext('RF EDGE ->', 43.5, 28.0, 'Cmts.User', 0.8))
O.append(grtext('ANT KEEPOUT: no copper/components (Raytac -1MV2 TBD-verify)', 43.25, 8.4, 'Cmts.User', 0.6))
O.append(grtext('BATTERY 503040-class REGION, BOTTOM SIDE (TBD)', 22.5, 15.0, 'B.SilkS', 1.0))
O.append('\t(gr_rect (start 2 2) (end 43 28) (layer "Cmts.User") (width 0.1) (fill none) (tstamp %s))' % GB.ts_of('batrect'))
O.append(')')
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', 'w', encoding='utf-8').write('\n'.join(O) + '\n')
print('v3 pcb complete', len(O))
