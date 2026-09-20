import re
ra = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py').read()
rb = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py').read()
A = [
    ("('R5001', R6, 31.0, 24.0, 0, '')", "('R5001', R6, 29.0, 23.0, 0, '')"),
    ("('C5001', C6, 22.0, 26.8, 0, '')", "('C5001', C6, 23.0, 26.8, 0, '')"),
    ("('C6004', C8, 24.5, 26.5, 0, '')", "('C6004', C8, 27.0, 24.5, 0, '')"),
    ("('TP117', 'ARTHUR:TP_SMD_1x1mm', 30.5, 25.0, 0, '')", "('TP117', 'ARTHUR:TP_SMD_1x1mm', 32.5, 24.5, 0, '')"),
    ("('TP118', 'ARTHUR:TP_SMD_1x1mm', 30.0, 22.0, 0, '')", "('TP118', 'ARTHUR:TP_SMD_1x1mm', 30.0, 22.0, 0, '')"),
    ("('TP115', 'ARTHUR:TP_SMD_1x1mm', 27.5, 21.3, 0, '')", "('TP115', 'ARTHUR:TP_SMD_1x1mm', 30.5, 21.3, 0, '')"),
    ("('TP116', 'ARTHUR:TP_SMD_1x1mm', 28.0, 19.6, 0, '')", "('TP116', 'ARTHUR:TP_SMD_1x1mm', 30.0, 19.6, 0, '')"),
    ("('TP605', 'ARTHUR:TP_SMD_1x1mm', 16.0, 1.1, 0, '')", "('TP605', 'ARTHUR:TP_SMD_1x1mm', 14.5, 1.1, 0, '')"),
    ("('TP606', 'ARTHUR:TP_SMD_1x1mm', 18.5, 1.1, 0, '')", "('TP606', 'ARTHUR:TP_SMD_1x1mm', 17.0, 1.1, 0, '')"),
    ("('TP607', 'ARTHUR:TP_SMD_1x1mm', 21.0, 1.1, 0, '')", "('TP607', 'ARTHUR:TP_SMD_1x1mm', 19.5, 1.1, 0, '')"),
    ("('TP608', 'ARTHUR:TP_SMD_1x1mm', 23.5, 1.1, 0, '')", "('TP608', 'ARTHUR:TP_SMD_1x1mm', 21.0, 1.1, 0, '')"),
    ("('TP609', 'ARTHUR:TP_SMD_1x1mm', 26.0, 1.1, 0, '')", "('TP609', 'ARTHUR:TP_SMD_1x1mm', 30.0, 1.1, 0, '')"),
    ("('TP113', 'ARTHUR:TP_SMD_1x1mm', 11.0, 6.0, 0, '')", "('TP113', 'ARTHUR:TP_SMD_1x1mm', 13.0, 6.0, 0, '')"),
    ("('TP114', 'ARTHUR:TP_SMD_1x1mm', 11.0, 4.3, 0, '')", "('TP114', 'ARTHUR:TP_SMD_1x1mm', 13.0, 4.3, 0, '')"),
    ("('TP610', 'ARTHUR:TP_SMD_1x1mm', 28.5, 1.1, 0, '')", "('TP610', 'ARTHUR:TP_SMD_1x1mm', 1.3, 18.5, 0, '')"),
    ("('TP611', 'ARTHUR:TP_SMD_1x1mm', 31.0, 1.1, 0, '')", "('TP611', 'ARTHUR:TP_SMD_1x1mm', 5.5, 18.0, 0, '')"),
]
for old, new in A:
    assert old in ra, old[:50]
    ra = ra.replace(old, new)
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py', 'w').write(ra)
B = [
    ("('C7001', C8, 30.0, 22.0, 0, '')", "('C7001', C8, 39.5, 19.5, 0, '')"),
    ("('C7002', C6, 30.0, 19.5, 0, '')", "('C7002', C6, 24.5, 22.0, 0, '')"),
    ("('D301', 24.0, 10.0, 0, 'DNP-BOTTOM', 'B.Cu')", "('D301', 24.0, 10.0, 0, 'DNP-BOTTOM', 'B.Cu')"),
]
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py', 'w').write(rb)
print('v5 rows_a done (rows_b via emitter-side lists)')
