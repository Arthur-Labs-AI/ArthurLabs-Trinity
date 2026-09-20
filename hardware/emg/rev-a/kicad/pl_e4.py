import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_e2 as E
import pl_rows_a as A
import pl_rows_b as B
F = []
F.append('ROWS %d EXTRA %d' % (len(A.ROWS_A) + len(B.ROWS_B), 14))
for (r, fp, x, y, rot, flag) in A.ROWS_A + B.ROWS_B:
    layer = 'B.Cu' if r == 'J8001' else 'F.Cu'
    pin2net = E.FULLEX.get(r, {})
    pads = E.PADLIB[fp]
    n_got = sum(1 for p in pads for b in pads[p])
    F.append('%s %s %s pads=%d have_nets=%d' % (r, fp.split(':')[1][:24], layer, n_got, len(pin2net)))
open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\padsum.txt', 'w').write('\n'.join(F))
print('padsum done')
