import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_genv2 as G
import pl_v2d as VD
import pl_final_b as FB
import hashlib
O = []
O.append('(kicad_pcb (version 20260206) (generator "ARTHUR-placement") (generator_version "10.0")')
O.append('\t(general (thickness 1.6))')
O.append('\t(paper "A4")')
O.append('\t(title_block (title "ARTHUR EMG Rev A") (company "A.R.T.H.U.R.") (rev "A-placement"))')
O.append(FB.LAYERS_TXT.rstrip())
O.append(FB.SETUP_TXT.rstrip())
O.append(FB.NETCLASS_TXT.rstrip())
O.append('\t(net 0 "")')
for code in sorted(G.NETS.keys(), key=lambda c: int(c)):
    O.append('\t(net %s "%s")' % (code, G.NETS[code]))
open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\headv2.txt', 'w').write('\n'.join(O))
print('v2 head ok', len(O))
