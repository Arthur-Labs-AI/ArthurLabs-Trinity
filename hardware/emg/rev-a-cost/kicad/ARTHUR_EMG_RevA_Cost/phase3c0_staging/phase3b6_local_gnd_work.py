from phase3b6_local_gnd_inspect import *
import shutil
assert sha(BASE+'.kicad_pcb')=='4683602370c4c6ff2b84c2edf484d481af3904598f8bb5fdb9d96649f18020e5'
CAND='ARTHUR_EMG_RevA_Cost_Phase3B6_LocalGNDCandidate'
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));c,pads=conn(b)
assert all(c[k]['pads']==[k] and not c[k]['zones'] for k in TARGETS)
plan=json.loads((D/'phase3b6_local_gnd_selected_plan.json').read_text());added=[];net=b.FindNet('GND').GetNetCode()
for k,q in plan.items():
 for s,e in zip(q['points'],q['points'][1:]):
  t=p.PCB_TRACK(b);t.SetStart(vec(s));t.SetEnd(vec(e));t.SetLayer(p.F_Cu);t.SetWidth(p.FromMM(q['width_mm']));t.SetNetCode(net);b.Add(t)
  added.append({'target':k,'uuid':uid(t),'type':'segment','start':s,'end':e,'width_mm':q['width_mm'],'layer':'F.Cu','length_mm':p.ToMM(t.GetLength())})
 t=p.PCB_VIA(b);t.SetPosition(vec(q['via_position']));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetViaType(p.VIATYPE_THROUGH);t.SetWidth(p.FromMM(q['diameter_mm']));t.SetDrill(p.FromMM(q['drill_mm']));t.SetNetCode(net);b.Add(t)
 added.append({'target':k,'uuid':uid(t),'type':'via','position':q['via_position'],'diameter_mm':q['diameter_mm'],'drill_mm':q['drill_mm']})
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
p.SaveBoard(str(D/(CAND+'.kicad_pcb')),b)
(D/'phase3b6_local_gnd_added.json').write_text(json.dumps(added,indent=2)+'\n')
print('Added',sum(x['type']=='segment' for x in added),'GND segments and four ordinary GND through-vias')
