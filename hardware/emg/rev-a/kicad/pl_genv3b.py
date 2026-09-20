import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_genv3 as G3
import hashlib
def ts_of(s):
    h = hashlib.md5(s.encode()).hexdigest()
    return h[:8] + '-' + h[8:12] + '-4' + h[13:16] + '-8' + h[16:19] + '-' + h[19:31]
print('v3b ok')
