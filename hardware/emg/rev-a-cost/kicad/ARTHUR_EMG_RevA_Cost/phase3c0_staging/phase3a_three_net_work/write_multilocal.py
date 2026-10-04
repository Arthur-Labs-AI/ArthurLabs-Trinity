from pathlib import Path
import json,uuid,shutil
p=Path('/home/kaloyan/Projects/A.R.T.H.U.R/hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost');src=p/'ARTHUR_EMG_RevA_Cost_Phase3A_Recovered.kicad_pcb';s=src.read_text();r=json.load(open('/tmp/arthur_phase3a/multilocal_routes.json'))
ends={'MCU_CS_N':[(49,12.95),(52.25,12.95)],'MCU_SCLK':[(54,13.35),(53.15,13.35)],'MCU_MOSI':[(51,14.15),(51.4,13.75),(52.25,13.75)]}
add=''
for n,ss in r['routes'].items():
 for pts in [r['front'][n],ends[n]]:
  ss.extend((a,b,'F.Cu') for a,b in zip(pts,pts[1:]))
 for a,b,l in ss:
  a=[round(x,6) for x in a];b=[round(x,6) for x in b]
  add+=f'\t(segment\n\t\t(start {a[0]} {a[1]})\n\t\t(end {b[0]} {b[1]})\n\t\t(width 0.2)\n\t\t(layer "{l}")\n\t\t(net "{n}")\n\t\t(uuid "{uuid.uuid4()}")\n\t)\n'
 for v in r['extra_vias'][n]:add+=f'\t(via\n\t\t(at {v[0]} {v[1]})\n\t\t(size 0.5)\n\t\t(drill 0.3)\n\t\t(layers "F.Cu" "B.Cu")\n\t\t(net "{n}")\n\t\t(uuid "{uuid.uuid4()}")\n\t)\n'
i=s.rfind(')');dst=p/'phase3a_three_bundle_candidate.kicad_pcb';dst.write_text(s[:i]+add+s[i:])
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(src.with_suffix(ext),dst.with_suffix(ext))
