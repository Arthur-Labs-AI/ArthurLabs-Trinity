import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
parts = t.split('(footprint "')
for p in parts[1:]:
    m = re.search(r'\(property "Reference" "([^"]+)"', p)
    a = re.search(r'\(layer "([^"]+)"\)', p)
    if m and m.group(1) in ('J8001', 'U906', 'TP118', 'TP115', 'D101', 'D401', 'U901', 'TP605'):
        print(m.group(1), a.group(1) if a else '?')
