from pathlib import Path
import re,uuid,shutil,json
p=Path('/home/kaloyan/Projects/A.R.T.H.U.R/hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost');src=p/'ARTHUR_EMG_RevA_Cost_Phase3A_Recovered.kicad_pcb';s=src.read_text()
routes={
'MCU_CS_N':[(24.075,5.95),(23.5,6.525),(23.5,19),(24,19.5),(39.8,19.5),(40.3,19),(40.3,14.2),(41.55,12.95),(49,12.95)],
'MCU_SCLK':[(22.775,6.1),(23.05,6.375),(23.05,19.45),(23.55,19.95),(40.25,19.95),(40.75,19.45),(40.75,14.6),(42,13.35),(54,13.35)],
'MCU_MOSI':[(22.775,6.9),(22.6,7.075),(22.6,19.9),(23.1,20.4),(40.7,20.4),(41.2,19.9),(41.2,15.4),(42.45,14.15),(51,14.15)]}
front={
'MCU_CS_N':[(24.075,4.15),(24.075,5.95)],
'MCU_SCLK':[(22.775,4.15),(22.775,6.1)],
'MCU_MOSI':[(21.475,4.15),(21.475,5.6),(22.775,6.9)]}
ends={'MCU_CS_N':[(49,12.95),(52.25,12.95)],'MCU_SCLK':[(54,13.35),(53.15,13.35)],'MCU_MOSI':[(51,14.15),(51.4,13.75),(52.25,13.75)]}
add=''
for layer,rs in [('B.Cu',routes),('F.Cu',front),('F.Cu',ends)]:
 for net,pts in rs.items():
  for a,b in zip(pts,pts[1:]):
   add+=f'\t(segment\n\t\t(start {a[0]} {a[1]})\n\t\t(end {b[0]} {b[1]})\n\t\t(width 0.2)\n\t\t(layer "{layer}")\n\t\t(net "{net}")\n\t\t(uuid "{uuid.uuid4()}" )\n\t)\n'
i=s.rfind(')');dst=p/'phase3a_southern_bundle_test.kicad_pcb';dst.write_text(s[:i]+add+s[i:])
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(src.with_suffix(ext),dst.with_suffix(ext))
