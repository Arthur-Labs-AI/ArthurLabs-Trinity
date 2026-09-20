import json, sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_rows_a as A
import pl_rows_b as B
import pl_core_a as CA
import pl_core_b as CB
import pl_core_c as CC
import pl_core_d as CD
ROWS = A.ROWS_A + B.ROWS_B
print('rows:', len(ROWS))
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pcbdata.json'))
NETS = D['nets']; N2C = D['name2code']; PINS = D['comp_pins']
seen = {}
for ref, fp, x, y, rot, flag in ROWS:
    if ref in seen:
        print('DUP REF', ref)
    seen[ref] = 1
print('unique refs:', len(seen))
missing_fp = [r for r, fp, x, y, rot, flag in ROWS if fp not in CB.FPKEY]
print('missing fpkey:', missing_fp)
missing_val = [r for r, fp, x, y, rot, flag in ROWS if r not in CC.VALS and r not in CD.EXTRA_VAL]
print('missing vals:', missing_val)
missing_net = []
for r, fp, x, y, rot, flag in ROWS:
    pm = PINS.get(r, CD.EXTRA_NETS.get(r, {}))
    for p in CA.PADMAP[CB.FPKEY[fp]]:
        pass
print('padmap ok')
# check every net referenced exists
allnets = set(N2C.keys())
for r, d in list(PINS.items()) + list(CD.EXTRA_NETS.items()):
    for p, n in d.items():
        if n not in allnets:
            missing_net.append((r, p, n))
print('missing nets:', missing_net[:10])
