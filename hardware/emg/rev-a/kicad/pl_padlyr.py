import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
parts = t.split('(footprint "')
for p in parts[1:]:
    m = re.search(r'\(property "Reference" "([^"]+)"', p)
    if m and m.group(1) in ('U906', 'TP118', 'D101'):
        print('=' * 10, m.group(1))
        for pm in re.finditer(r'\(pad "([^"]+)"[^\(]*\(layers ([^\)]+)\)', p):
            print('  pad', pm.group(1), pm.group(2))
            break
        # print first pad block layers
        i = p.find('(pad ')
        print('  first pad layers:', re.search(r'\(layers ([^\)]+)\)', p[i:i+500]).group(1) if i > 0 else '?')
