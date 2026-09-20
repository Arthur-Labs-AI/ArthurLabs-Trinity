import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.kicad_sym', encoding='utf-8').read().splitlines()
starts = []
for i, l in enumerate(t):
    m = re.match(r'\t\(symbol "([A-Za-z0-9_]+)"$', l)
    if m:
        starts.append((m.group(1), i))
out = []
for idx, (name, i0) in enumerate(starts):
    if name in ('BQ24074', 'TPD4E05U06', 'TPS63031', 'TPS7A2030', 'USB_C', 'MDBT50Q_1MV2', 'ARM_SWD_10', 'EMG_CONN', 'LIPO_3PIN', 'RLD_CONN', 'NMOS_INTERLOCK', 'L_BUCKBOOST'):
        i1 = starts[idx + 1][1] if idx + 1 < len(starts) else len(t)
        seg = '\n'.join(t[i0:i1])
        pins = re.findall(r'\(number "([^"]+)"', seg)
        names = re.findall(r'\(name "([^"]+)"', seg)
        out.append(name + ': pins=' + str(pins))
        out.append('   names=' + str(names[:60]))
open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\symct.txt', 'w').write('\n'.join(out))
print('wrote', len(out), 'entries')
