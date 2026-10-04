import pcbnew as p,pathlib,json,hashlib,shutil
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;BASE='ARTHUR_EMG_RevA_Cost_Phase3B4_RLDClean';CAND='ARTHUR_EMG_RevA_Cost_Phase3B5E_VCMExceptionCandidate';OLD='30a501c9-ab5c-4380-ba9f-44465f57214b';EXPECTED='14c41b66ab073d8f9e4891cd979d336f404ffbfefe862ff217cee983cd2b3f9a'
def sha(n):return hashlib.sha256((D/n).read_bytes()).hexdigest()
def uid(t):return t.m_Uuid.AsString()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
assert sha(BASE+'.kicad_pcb')==EXPECTED
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));old=next(t for t in b.GetTracks() if uid(t)==OLD)
assert old.GetNetname()=='VCM' and old.GetLayer()==p.F_Cu and old.GetWidth()==p.FromMM(.15)
assert old.GetStart()==p.VECTOR2I(p.FromMM(46.75),p.FromMM(19.2)) and old.GetEnd()==p.VECTOR2I(p.FromMM(46.75),p.FromMM(21.15))
protected={f.name:sha(f.name) for f in D.iterdir() if f.is_file() and (f.name in ['AGENTS.md','PHASE3A_ROUTING_FREEZE.md','PHASE3B_ROUTING_DISCOVERY.md','phase3a_routing_freeze.json','ARTHUR_EMG_RevA_Cost.kicad_pcb'] or any(x in f.name for x in ['Phase3B1_','Phase3B2_','Phase3B3_','Phase3B4_']) or f.name.startswith(('phase3b1_','phase3b2_','phase3b3_','phase3b4_','phase3b5_','PHASE3B1_','PHASE3B2_','PHASE3B3_','PHASE3B4_','PHASE3B5_')))}
snap={'authoritative_base':BASE+'.kicad_pcb','base_sha256':EXPECTED,'old_uuid':OLD,'old_start':xy(old.GetStart()),'old_end':xy(old.GetEnd()),'old_width_mm':.15,'old_layer':'F.Cu','original_copper':[{'uuid':uid(t),'net':t.GetNetname(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'type':t.GetClass(),'layer':b.GetLayerName(t.GetLayer()),'width_mm':p.ToMM(t.GetWidth(p.F_Cu) if isinstance(t,p.PCB_VIA) else t.GetWidth())} for t in b.GetTracks()],'protected_file_sha256':protected}
(D/'phase3b5e_vcm_exception_baseline_geometry.json').write_text(json.dumps(snap,indent=2))
b.Remove(old);pts=[(46.75,19.2),(47.5,19.2),(47.5,21.15),(46.75,21.15)];newids=[]
for a,z in zip(pts,pts[1:]):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(p.FromMM(a[0]),p.FromMM(a[1])));t.SetEnd(p.VECTOR2I(p.FromMM(z[0]),p.FromMM(z[1])));t.SetWidth(p.FromMM(.15));t.SetLayer(p.F_Cu);t.SetNetCode(b.FindNet('VCM').GetNetCode());b.Add(t);newids.append(uid(t))
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
p.SaveBoard(str(D/(CAND+'.kicad_pcb')),b)
(D/'phase3b5e_vcm_exception_added.json').write_text(json.dumps({'removed_uuid':OLD,'added_uuids':newids,'path':pts},indent=2))
print('Replaced only authorized VCM segment; no AFE copper or vias added.')
