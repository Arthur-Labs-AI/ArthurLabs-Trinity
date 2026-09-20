import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_e2 as E
O = []
O.append('(kicad_pcb (version 20260206) (generator "ARTHUR-placement") (generator_version "10.0")')
O.append('\t(general (thickness 1.6))')
O.append('\t(paper "A4")')
O.append('\t(title_block (title "ARTHUR EMG Rev A") (company "A.R.T.H.U.R.") (rev "A-placement"))')
import pl_final_b as FB
O.append(FB.LAYERS_TXT.rstrip())
O.append(FB.SETUP_TXT.rstrip())
O.append(FB.NETCLASS_TXT.rstrip())
O.append('\t(net 0 "")')
for code in sorted(E.NETS.keys(), key=lambda c: int(c)):
    O.append('\t(net %s "%s")' % (code, E.NETS[code]))
open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\head.txt', 'w').write('\n'.join(O))
print('head written', len(O))
