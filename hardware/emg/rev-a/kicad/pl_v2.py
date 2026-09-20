import json, sys, re
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_rows_a as A
import pl_rows_b as B
import pl_core_b as CB
import pl_core_c as CC
import pl_core_d as CD
import pl_final_b as FB
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pcbdata.json'))
NETS = D['nets']
N2C = D['name2code']
PINS = D['comp_pins']
PADLIB = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\padlib.json'))
GFX = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\gfx.json'))
print('v2 loaded')
