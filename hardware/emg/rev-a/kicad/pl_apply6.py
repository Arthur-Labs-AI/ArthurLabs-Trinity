ra = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py').read()
rb = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py').read()
A = [
    ("('U6001', 'Package_QFP:TQFP-64_10x10mm_P0.5mm', 14.5, 16.0, 0, '')", "('U6001', 'Package_QFP:TQFP-64_10x10mm_P0.5mm', 14.5, 17.5, 0, '')"),
    ("('C6003', C8, 8.0, 16.0, 0, '')", "('C6003', C8, 16.25, 24.5, 0, '')"),
]
for old, new in A:
    assert old in ra, old[:50]
    ra = ra.replace(old, new)
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py', 'w').write(ra)
B = [
    ("('R5001', R6, 31.0, 24.0, 0, '')", "XXX-NOT-PRESENT"),
]
print('v6a rows_a done')
