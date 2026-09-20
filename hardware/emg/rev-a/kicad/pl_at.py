import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
parts = t.split('(footprint "')
for p in parts[1:]:
    lib = p.split('"')[0]
    m = re.search(r'\(property "Reference" "([^"]+)"', p)
    a = re.search(r'\(at ([^\)]+)\)', p)
    if m:
        print(m.group(1), '|', lib.split(':')[1][:28], '| at', a.group(1) if a else '?')
