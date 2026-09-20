import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
for ref in ['"C4001"', '"C4002"', '"C4003"', '"C4004"', '"L4001"']:
    i = t.find('(property "Reference" ' + ref)
    seg = t[max(0, i - 1200):i + 300]
    print('=' * 15, ref)
    for m in re.finditer(r'\(pad "(\d+)"[^\(]*\(at ([^\)]+)\)[^\(]*\(size ([^\)]+)\)[^\(]*\(net (\d+) "([^"]*)"\)', seg):
        print('  pad', m.group(1), 'at', m.group(2), 'size', m.group(3), 'net', m.group(5))
