import pcbnew as p,json,pathlib,hashlib
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent
BASE='ARTHUR_EMG_RevA_Cost_Phase3B5B_OpAmpSupplyClean'
assert hashlib.sha256((D/(BASE+'.kicad_pcb')).read_bytes()).hexdigest()=='350d90a013e0a1cfbe44a16e1b6b51dd9c177fac78fc8104aac2e37f2ee91777'
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));b.BuildConnectivity();c=b.GetConnectivity()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
allpads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()}
groups=set()
for k,x in allpads.items():
 if x.GetNetname()=='AFE_3V0':
  g=tuple(sorted({k}|{t.GetParentFootprint().GetReference()+'.'+t.GetNumber() for t in c.GetConnectedItems(x) if isinstance(t,p.PAD)}));groups.add(g)
  print(k,xy(x.GetPosition()),xy(x.GetSize()),g)
print('GROUPS',len(groups))
for t in b.GetTracks():
 if t.GetNetname()=='AFE_3V0':print('COPPER',t.m_Uuid.AsString(),b.GetLayerName(t.GetLayer()),xy(t.GetStart()),xy(t.GetEnd()),p.ToMM(t.GetWidth()),'VIA' if isinstance(t,p.PCB_VIA) else '')
for f in b.GetFootprints():
 x,y=xy(f.GetPosition())
 if 0<x<44 and 23<y<28:print('NEAR',f.GetReference(),xy(f.GetPosition()))
(D/'phase3b5c_clamp_rail_preflight.json').write_text(json.dumps({'input_sha256':hashlib.sha256((D/(BASE+'.kicad_pcb')).read_bytes()).hexdigest(),'afe_groups_before':[list(g) for g in sorted(groups)],'expected_afe_groups_after':len(groups)-8,'expected_unconnected_pairs_after':97},indent=2))
