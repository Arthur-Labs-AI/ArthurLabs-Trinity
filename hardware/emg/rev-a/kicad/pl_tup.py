import re
for fn in [r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_a.py', r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\pl_rows_b.py']:
    t = open(fn).read()
    for m in re.finditer(r"\('[^']+', [^\n]+\n?", t):
        s = m.group(0).strip()
        if s.startswith("('") and s.endswith('),'):
            n = s.count(',')
            if n < 5:
                print(fn.split(chr(92))[-1], n, s[:90])
