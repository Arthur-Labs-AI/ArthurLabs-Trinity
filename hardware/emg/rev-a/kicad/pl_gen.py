import json, sys, hashlib
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_rows_a as A
import pl_rows_b as B
import pl_core_a as CA
import pl_core_b as CB
import pl_core_c as CC
import pl_core_d as CD
import pl_final_b as FB
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pcbdata.json'))
NETS = D['nets']
N2C = D['name2code']
PINS = D['comp_pins']
ROWS = A.ROWS_A + B.ROWS_B
VALOF = dict(CC.VALS)
for k in ['TP201', 'TP401', 'TP402', 'TP601', 'TP602', 'TP603', 'TP604', 'TP605', 'TP606', 'TP607', 'TP608', 'TP609', 'TP610', 'TP611', 'TP111', 'TP112', 'TP113', 'TP114', 'TP115', 'TP116', 'TP117', 'TP118']:
    VALOF[k] = 'TP_SMD'
for k, v in CD.EXTRA_VAL.items():
    VALOF[k] = v
FPOF = {}
for (r, fp, x, y, rot, flag) in ROWS:
    FPOF[r] = fp
for k, v in CD.EXTRA_FP.items():
    FPOF[k] = v
FULLEX = {}
for r, d in PINS.items():
    FULLEX[r] = dict(d)
for r, d in CD.EXTRA_NETS.items():
    FULLEX[r] = dict(d)
OUT = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb'
EXTRA_ROWS = [
    ('CM101', 4.5, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM102', 4.5, 8.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM201', 12.5, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM202', 12.5, 8.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM301', 20.5, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM302', 20.5, 8.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM401', 28.5, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('CM402', 28.5, 8.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('D101', 8.0, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('D201', 16.0, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('D301', 24.0, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('D401', 32.0, 10.0, 0, 'DNP-BOTTOM', 'B.Cu'),
    ('C607B', 21.5, 12.3, 0, 'COMPANION', 'F.Cu'),
    ('C608B', 21.5, 21.7, 0, 'COMPANION', 'F.Cu'),
]
J8001B = ('J8001', 'Connector_PinHeader_1.27mm:PinHeader_2x05_P1.27mm_Vertical_SMD', 12.0, 22.0, 0, 'BOTTOM')
print('gen data ready', len(ROWS))
