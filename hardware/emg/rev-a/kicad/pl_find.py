t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
for ref in ['"R102"', '"R301"', '"U6001"', '"D201"']:
    i = t.find('(property "Reference" ' + ref)
    seg = t[max(0, i - 800):i + 100]
    print('=' * 20, ref)
    print(seg[:900])
