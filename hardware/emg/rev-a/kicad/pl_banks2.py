import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
i = t.find('(property "Reference" "U6001"')
seg = t[max(0, i - 600):i + 9000]
for m in re.finditer(r'\(pad', seg):
    blk = seg[m.start():m.start() + 420]
    num = re.search(r'\(pad "([^"]+)"', blk)
    at = re.search(r'\(at\s+([^\)]+)\)', blk)
    net = re.search(r'\(net \d+ "([^"]*)"\)', blk)
    if num and num.group(1) in ('19', '21', '22', '24', '25', '26', '28', '30', '48', '50', '52', '54', '55', '56', '59', '60', '61', '62', '63'):
        print('pin', num.group(1), 'at', at.group(1) if at else '?', net.group(1) if net else '?')
