import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_f1 as F1
import pl_f2 as F2
import pl_final_b as FB
O = []
O.append('(kicad_pcb (version 20260206) (generator "ARTHUR-placement") (generator_version "10.0")')
O.append('\t(general (thickness 1.6))')
O.append('\t(paper "A4")')
O.append('\t(title_block (title "ARTHUR EMG Rev A") (company "A.R.T.H.U.R.") (rev "A-placement"))')
O.append(FB.LAYERS_TXT.rstrip())
O.append(FB.SETUP_TXT.rstrip())
O.append(FB.NETCLASS_TXT.rstrip())
O.append('\t(net 0 "")')
for code in sorted(F1.NETS.keys(), key=lambda c: int(c)):
    O.append('\t(net %s "%s")' % (code, F1.NETS[code]))
open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\head2.txt', 'w').write('\n'.join(O))
print('f3 head ok', len(O))
