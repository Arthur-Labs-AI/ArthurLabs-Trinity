import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
for ref in ['"R102"', '"C6007"', '"U904"', '"U906"', '"C608B"', '"U901"']:
    i = t.find('(property "Reference" ' + ref)
    seg = t[max(0, i - 900):i + 200]
    for m in re.finditer(r'\(pad "(\d+)"[^\(]*\(at ([^\)]+)\)[^\(]*\(net (\d+) "([^"]*)"\)', seg):
        print(ref, 'pad', m.group(1), 'at', m.group(2), 'net', m.group(4))
    ai = seg.find('(at ')
    print(ref, 'instance at:', seg[ai:ai + 40].splitlines()[0] if ai > 0 else '?')
