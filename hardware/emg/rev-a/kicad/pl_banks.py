import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
i = t.find('(property "Reference" "U6001"')
seg = t[max(0, i - 100):i + 12000]
for m in re.finditer(r'\(pad "(\d+)"[^\(]*\(at ([^\)]+)\)[^\(]*\(net \d+ "([^"]*)"\)', seg):
    if m.group(1) in ('19', '21', '22', '24', '25', '26', '28', '30', '48', '50', '52', '54', '55', '56', '59', '60', '61', '62', '63'):
        print('pin', m.group(1), 'at', m.group(2), m.group(3))
