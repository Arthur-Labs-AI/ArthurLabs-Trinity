ra = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py').read()
import re
n = 0
def mv(oldxy, newxy, ref):
    global n
    pat = "('%s', R6, %s, 90, '')" % (ref, oldxy)
    new = "('%s', R6, %s, 90, '')" % (ref, newxy)
    assert pat in ra, pat
    return ra.replace(pat, new)
for ref, ox, oy, nx, ny in [
    ('R101', '2.3, 22.0', '3.5, 22.6', 0, 0),
    ('R102', '6.7, 22.0', '5.5, 22.6', 0, 0),
    ('R201', '10.3, 22.0', '11.5, 22.6', 0, 0),
    ('R202', '14.7, 22.0', '13.5, 22.6', 0, 0),
    ('R301', '18.3, 22.0', '19.5, 22.6', 0, 0),
    ('R302', '22.7, 22.0', '21.5, 22.6', 0, 0),
    ('R401', '26.8, 22.0', '27.5, 22.6', 0, 0),
    ('R402', '30.2, 22.0', '29.5, 22.6', 0, 0),
]:
    pat = "('%s', R6, %s, 90, '')" % (ref, ox)
    new = "('%s', R6, %s, 90, '')" % (ref, nx)
    assert pat in ra, pat
    ra = ra.replace(pat, new)
    n += 1
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py', 'w').write(ra)
print('R_SER narrowed+lifted', n)
