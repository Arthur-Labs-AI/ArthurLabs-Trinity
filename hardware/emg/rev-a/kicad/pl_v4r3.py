t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py').read()
olds = [
    ("('C4004', C8, 33.5, 2.0, 0, '')", "('C4004', C8, 36.0, 8.0, 0, '')"),
    ("('R3004', R6, 31.0, 7.5, 0, '')", "('R3004', R6, 42.5, 8.0, 0, '')"),
]
for old, new in olds:
    assert old in t, old[:50]
    t = t.replace(old, new)
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py', 'w').write(t)
print('v4r3 rows done')
