import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.kicad_sym', encoding='utf-8').read()
# find symbol blocks and their pin numbers
for name in ['BQ24074', 'TPS63031', 'TPD4E05U06', 'USB_C', 'MDBT50Q', 'ADS1294', 'TPS7A2030', 'BUF_IOFF', '2N7002']:
    idx = [m.start() for m in re.finditer(r'\(symbol "' + name + r'"', t)]
    print(name, 'blocks at', idx)
