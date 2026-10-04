import pcbnew as p, pathlib,json,hashlib,shutil
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;BASE='ARTHUR_EMG_RevA_Cost_Phase3B3_FollowersClean';CAND='ARTHUR_EMG_RevA_Cost_Phase3B4_RLDCandidate'
EXPECTED='406ccfa5d9b22dc57a04ca05d7afbf9095935f2ff90baab1c2c51b230d8d604e'
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
assert sha(D/(BASE+'.kicad_pcb'))==EXPECTED
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));b.BuildConnectivity();c=b.GetConnectivity()
def uid(t):return t.m_Uuid.AsString()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
pads={f.GetReference()+'.'+pad.GetNumber():pad for f in b.GetFootprints() for pad in f.Pads()}
scopes={'RLD_SAFE':['R5002.2','J5001.2']}
protected=[x for x in D.iterdir() if x.is_file() and (x.name in ['AGENTS.md','PHASE3A_ROUTING_FREEZE.md','PHASE3B_ROUTING_DISCOVERY.md','phase3a_routing_freeze.json','ARTHUR_EMG_RevA_Cost.kicad_pcb'] or 'Phase3B1_' in x.name or 'Phase3B2_' in x.name or 'Phase3B3_' in x.name or x.name.startswith(('phase3b1_','phase3b2_','phase3b3_','phase3a_three_net_','PHASE3B1_','PHASE3B2_','PHASE3B3_','PHASE3A_THREE_')))]
snapshot={'base_sha256':EXPECTED,'protected_file_sha256':{x.name:sha(x) for x in protected},'tracks':[{'uuid':uid(t),'net':t.GetNetname(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'layer':b.GetLayerName(t.GetLayer()),'type':t.GetClass()} for t in b.GetTracks()],'targets':{}}
for net,keys in scopes.items():
 snapshot['targets'][net]={k:{'position':xy(pads[k].GetPosition()),'connected_pads':sorted({k}|{x.GetParentFootprint().GetReference()+'.'+x.GetNumber() for x in c.GetConnectedItems(pads[k]) if isinstance(x,p.PAD)})} for k in keys}
 assert all(snapshot['targets'][net][k]['connected_pads']==[k] for k in keys)
 print(net, snapshot['targets'][net])
(D/'phase3b4_rld_baseline_geometry.json').write_text(json.dumps(snapshot,indent=2))
added={}
for net,keys in scopes.items():
 t=p.PCB_TRACK(b);t.SetStart(pads[keys[0]].GetPosition());t.SetEnd(pads[keys[1]].GetPosition());t.SetWidth(p.FromMM(.15));t.SetLayer(p.F_Cu);t.SetNetCode(b.FindNet(net).GetNetCode());b.Add(t);added[net]={'pads':keys,'track_uuid':uid(t)}
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
p.SaveBoard(str(D/(CAND+'.kicad_pcb')),b)
(D/'phase3b4_rld_added.json').write_text(json.dumps(added,indent=2))
print('Added one direct RLD_SAFE F.Cu route, zero vias.')
