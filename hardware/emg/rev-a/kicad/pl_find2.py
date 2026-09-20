t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR_EMG_RevA.kicad_pcb', encoding='utf-8').read()
import re
for m in re.finditer(r'\(footprint "([^"]+)"\n\t\t\(version[^@]*?\(at ([^\)]+)\)', t):
    pass
# simpler: find all footprint headers with their Reference
for m in re.finditer(r'\(footprint "([^"]+)"[^\)]*?\)\n\t\t\(layer[^\)]*?\)\n\t\t\(tstamp[^\)]*?\)\n\t\t\(at ([^\)]+)\)', t):
    pass
print('skip')
