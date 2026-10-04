import pcbnew as p,pathlib,json,hashlib,re,math
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent
BASE='ARTHUR_EMG_RevA_Cost_Phase3B5D_ADC3V0Clean'
TARGETS=['C501.1','C503.1','U503.11','J5001.1']
def sha(n):return hashlib.sha256((D/n).read_bytes()).hexdigest()
def uid(o):return o.m_Uuid.AsString()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def vec(q):return p.VECTOR2I(*[p.FromMM(v) for v in q])
def conn(b):
 b.BuildConnectivity();c=b.GetConnectivity();r={};pads={}
 for f in b.GetFootprints():
  for pad in f.Pads():
   k=f.GetReference()+'.'+pad.GetNumber();pads[k]=pad
   if not pad.GetNetCode():continue
   items=c.GetConnectedItems(pad);r[k]={'net':pad.GetNetname(),'pads':sorted({k}|{x.GetParentFootprint().GetReference()+'.'+x.GetNumber() for x in items if isinstance(x,p.PAD)}),'zones':sorted({uid(x) for x in items if isinstance(x,p.ZONE)})}
 return r,pads
def main():
 assert sha(BASE+'.kicad_pcb')=='4683602370c4c6ff2b84c2edf484d481af3904598f8bb5fdb9d96649f18020e5'
 b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));c,pads=conn(b)
 refs=sorted(set(re.findall(r'\(property "Reference" "([A-Z]+\d+)"',(D/'reference_vcm.kicad_sch').read_text())))
 local={k:v for k,v in c.items() if k.rsplit('.',1)[0] in refs and v['net']=='GND'}
 unresolved=sorted(k for k,v in local.items() if not v['zones']);print('LOCAL GND INVENTORY',json.dumps(local,indent=2))
 assert unresolved==sorted(TARGETS),('DISCREPANCY',unresolved)
 assert all(c[k]['net']=='GND' and c[k]['pads']==[k] and not c[k]['zones'] for k in TARGETS)
 core=c['C5001.1'];assert len(core['pads'])==54 and len(core['zones'])==2
 assert all(c[k]==core for k in ['C5002.1','R5004.1'])
 protected={f.name:sha(f.name) for f in D.iterdir() if f.is_file() and ('Phase3B' in f.name or 'phase3b' in f.name or 'PHASE3B' in f.name or f.name=='ARTHUR_EMG_RevA_Cost.kicad_pcb') and not any(x in f.name for x in ['Phase3B6','phase3b6','PHASE3B6'])}
 snap={'input_sha256':sha(BASE+'.kicad_pcb'),'local_reference_afe_footprints':refs,'local_gnd_inventory':local,'unresolved_local_gnd_pads':unresolved,'targets_before':{k:c[k] for k in TARGETS},'gnd_core_before':core,'all_pad_connectivity':c,'protected_file_sha256':protected}
 (D/'phase3b6_local_gnd_baseline_geometry.json').write_text(json.dumps(snap,indent=2)+'\n')
 items=list(b.GetTracks())+list(pads.values());layers=[p.F_Cu,p.B_Cu,p.In1_Cu,p.In2_Cu];net=b.FindNet('GND').GetNetCode()
 foreign={l:[o.GetEffectiveShape(l) for o in items if o.GetNetCode()!=net and o.GetLayerSet().Contains(l)] for l in layers}
 padshapes=[pad.GetEffectiveShape(p.F_Cu) for pad in pads.values() if pad.GetLayerSet().Contains(p.F_Cu)]
 holes=[p.SHAPE_CIRCLE(o.GetPosition(),o.GetDrillValue()//2) for o in b.GetTracks() if isinstance(o,p.PCB_VIA)]+[p.SHAPE_CIRCLE(o.GetPosition(),max(o.GetDrillSize().x,o.GetDrillSize().y)//2) for o in pads.values() if o.GetDrillSize().x>0]
 zones={z.GetLayer():z for z in b.Zones() if not z.GetIsRuleArea()}
 selected={}
 for k in TARGETS:
  start=xy(pads[k].GetPosition());candidates=[]
  # Enumerate short straight escapes on 0.05 mm offsets; cardinal routes win equal lengths.
  offsets=sorted([(i*.05,j*.05) for i in range(-50,51) for j in range(-50,51) if .5<=math.hypot(i*.05,j*.05)<=2.5],key=lambda q:((abs(q[0])+abs(q[1])) if k=='U503.11' else math.hypot(*q),q[0]!=0 and q[1]!=0))
  for dx,dy in offsets:
   length=(abs(dx)+abs(dy)) if k=='U503.11' else math.hypot(dx,dy)
   if candidates and length>candidates[0]['length_mm']+.20:break
   pos=[round(start[0]+dx,4),round(start[1]+dy,4)]
   points=[start,[pos[0],start[1]],pos] if k=='U503.11' and dx and dy else [start,pos]
   tracks=[]
   for s,e in zip(points,points[1:]):
    t=p.PCB_TRACK(b);t.SetStart(vec(s));t.SetEnd(vec(e));t.SetLayer(p.F_Cu);t.SetWidth(p.FromMM(.4));t.SetNetCode(net);tracks.append(t)
   if any(p.SHAPE.Collide(t.GetEffectiveShape(p.F_Cu),s,p.FromMM(.23)) for t in tracks for s in foreign[p.F_Cu]):continue
   v=p.PCB_VIA(b);v.SetPosition(vec(pos));v.SetLayerPair(p.F_Cu,p.B_Cu);v.SetViaType(p.VIATYPE_THROUGH);v.SetWidth(p.FromMM(.55));v.SetDrill(p.FromMM(.3));v.SetNetCode(net)
   if any(p.SHAPE.Collide(v.GetEffectiveShape(p.F_Cu),s,p.FromMM(.1)) for s in padshapes):continue
   if any(p.SHAPE.Collide(v.GetEffectiveShape(l),s,p.FromMM(.23)) for l in layers for s in foreign[l]):continue
   hole=p.SHAPE_CIRCLE(vec(pos),p.FromMM(.15))
   if any(p.SHAPE.Collide(hole,s,p.FromMM(.25)) for l in layers for s in foreign[l]):continue
   if any(p.SHAPE.Collide(hole,s,p.FromMM(.25)) for s in holes):continue
   if not all(zones[l].HitTestFilledArea(l,vec(pos)) for l in [p.In1_Cu,p.In2_Cu]):continue
   candidates.append({'start':start,'points':points,'via_position':pos,'length_mm':length,'width_mm':.4,'diameter_mm':.55,'drill_mm':.3,'layer':'F.Cu'})
  assert candidates,('NO SHORT LOCAL ESCAPE',k)
  # Prefer cardinal direction within 0.2 mm of the sampled shortest escape.
  candidates.sort(key=lambda q:(q['start'][0]!=q['via_position'][0] and q['start'][1]!=q['via_position'][1],q['length_mm']))
  selected[k]=candidates[0];print('SELECTED',k,selected[k])
 (D/'phase3b6_local_gnd_selected_plan.json').write_text(json.dumps(selected,indent=2)+'\n')
 print('PREFLIGHT PASS: exactly four isolated local GND groups; no other local unresolved GND pad')
if __name__=='__main__':main()
