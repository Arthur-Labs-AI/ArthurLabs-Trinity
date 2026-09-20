import re, collections
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
parts = t.split('(footprint "')
refs = collections.Counter()
for p in parts[1:]:
    m = re.search(r'\(property "Reference" "([^"]+)"', p)
    a = re.search(r'\(at ([^\)]+)\)', p)
    if m:
        refs[m.group(1)] += 1
        if refs[m.group(1)] > 1:
            print('DUP', m.group(1), a.group(1) if a else '?')
print('total instances:', sum(refs.values()), 'unique:', len(refs))
