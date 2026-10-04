import pathlib,json,math,pcbnew as p
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent
r=json.loads((D/'phase3b5d_adc3v0_verification.json').read_text())
a=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5C_ClampRailClean.kicad_pcb'));b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5D_ADC3V0Clean.kicad_pcb'))
za={z.GetLayer():z for z in a.Zones() if not z.GetIsRuleArea()};zb={z.GetLayer():z for z in b.Zones() if not z.GetIsRuleArea()};newids={x['uuid'] for x in json.loads((D/'phase3b5d_adc3v0_added.json').read_text())};tracks=[t for t in b.GetTracks() if t.m_Uuid.AsString() in newids and not isinstance(t,p.PCB_VIA)];v=[21.2,21.9]
def xy(q):return [p.ToMM(q.x),p.ToMM(q.y)]
audit={}
for t in tracks:
 s,e=xy(t.GetStart()),xy(t.GetEnd());length=math.dist(s,e);dx=(e[0]-s[0])/length;dy=(e[1]-s[1])/length;rad=p.ToMM(t.GetWidth())/2
 n=math.ceil(length/.01);across=math.ceil(2*rad/.02);points=set()
 for i in range(n+1):
  q=[s[j]+(e[j]-s[j])*i/n for j in range(2)]
  for j in range(across+1):
   h=-rad+2*rad*j/across;points.add((round((q[0]-dy*h)*1e6),round((q[1]+dx*h)*1e6)))
 # Round end caps sampled radially at <=0.02 mm, angular edge spacing <=0.01 mm.
 for q in [s,e]:
  for ri in range(1,math.ceil(rad/.02)+1):
   rho=rad*ri/math.ceil(rad/.02);angles=math.ceil(2*math.pi*rho/.01)
   for j in range(angles):
    ang=2*math.pi*j/angles;points.add((round((q[0]+rho*math.cos(ang))*1e6),round((q[1]+rho*math.sin(ang))*1e6)))
 l=p.In1_Cu if t.GetLayer()==p.F_Cu else p.In2_Cu;counts={'gnd_backed':0,'new_signal_via_antipad':0,'baseline_gnd_void':0,'unexplained':0};regions={k:[] for k in counts if k!='gnd_backed'}
 for x,y in points:
  q=p.VECTOR2I(x,y);pt=[x/1e6,y/1e6]
  if zb[l].HitTestFilledArea(l,q):kind='gnd_backed'
  elif math.dist(pt,v)<=.8001:kind='new_signal_via_antipad'
  elif not za[l].HitTestFilledArea(l,q):kind='baseline_gnd_void'
  else:kind='unexplained'
  counts[kind]+=1
  if kind!='gnd_backed':regions[kind].append(pt)
 assert not counts['unexplained'],(t.m_Uuid.AsString(),regions['unexplained'][:10])
 extents={k:({'min_xy':[min(q[j] for q in pts) for j in [0,1]],'max_xy':[max(q[j] for q in pts) for j in [0,1]]} if pts else None) for k,pts in regions.items()}
 audit[t.m_Uuid.AsString()]={'layer':b.GetLayerName(t.GetLayer()),'adjacent_plane':b.GetLayerName(l),'samples':len(points),'counts':counts,'missing_reference_extents':extents}
r['route_area_ground_audit']={'method':'Track strips sampled longitudinally <=0.01 mm and transversely <=0.02 mm, including round end caps; exact candidate/baseline filled-area point tests. Sampling is geometric evidence, not an electromagnetic simulation.','tracks':audit,'unexplained_samples':0}
(D/'phase3b5d_adc3v0_verification.json').write_text(json.dumps(r,indent=2)+'\n')
print('AREA AUDIT PASS',sum(x['samples'] for x in audit.values()),'samples',json.dumps({k:sum(x['counts'][k] for x in audit.values()) for k in ['gnd_backed','new_signal_via_antipad','baseline_gnd_void','unexplained']}))
