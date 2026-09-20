ra = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py').read()
rb = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py').read()
A = [
    ("('C6002', C6, 6.0, 21.0, 0, '')", "('C6002', C6, 4.5, 19.0, 0, '')"),
    ("('R5001', R6, 12.0, 8.0, 0, '')", "('R5001', R6, 13.5, 8.0, 0, '')"),
    ("('TP118', 'ARTHUR:TP_SMD_1x1mm', 30.0, 22.0, 0, '')", "('TP118', 'ARTHUR:TP_SMD_1x1mm', 30.0, 22.0, 0, '')"),
    ("('TP115', 'ARTHUR:TP_SMD_1x1mm', 30.5, 21.3, 0, '')", "('TP115', 'ARTHUR:TP_SMD_1x1mm', 32.0, 20.5, 0, '')"),
]
for old, new in A:
    assert old in ra, old[:50]
    ra = ra.replace(old, new)
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py', 'w').write(ra)
B = [
    ("('C2002', C8, 4.0, 11.5, 0, '')", "('C2002', C8, 2.5, 10.0, 0, '')"),
    ("('C4002', C6, 11.0, 2.0, 0, '')", "('C4002', C6, 13.0, 2.0, 0, '')"),
    ("('L4001', 'Inductor_SMD:L_1008_2520Metric', 29.0, 2.5, 0, 'PROV-MPN')", "('L4001', 'Inductor_SMD:L_1008_2520Metric', 24.0, 4.5, 0, 'PROV-MPN')"),
    ("('R404', R6, 30.7, 20.4, 90, '')", "('R404', R6, 30.7, 20.4, 90, '')"),
    ("('TP611', 'ARTHUR:TP_SMD_1x1mm', 5.5, 18.0, 0, '')", "('TP611', 'ARTHUR:TP_SMD_1x1mm', 3.0, 16.5, 0, '')"),
]
for old, new in B:
    assert old in rb, old[:50]
    rb = rb.replace(old, new)
open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py', 'w').write(rb)
print('close-out moves applied')
