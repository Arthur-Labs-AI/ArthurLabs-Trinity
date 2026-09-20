import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.pretty\TPS63031_DSK_2.5x2.0mm_P0.5mm.kicad_mod', encoding='utf-8').read()
for m in re.finditer(r'\(pad "(\d+)"', t):
    seg = t[m.start():m.start() + 200]
    at = re.search(r'\(at\s+([^\)]+)\)', seg)
    print('pad', m.group(1), 'at', at.group(1) if at else '?')
