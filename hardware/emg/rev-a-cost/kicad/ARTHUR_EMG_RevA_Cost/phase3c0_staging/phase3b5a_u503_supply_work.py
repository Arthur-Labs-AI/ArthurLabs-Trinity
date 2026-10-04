import pcbnew as p,pathlib,json,hashlib,shutil,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;BASE='ARTHUR_EMG_RevA_Cost_Phase3B5E_VCMExceptionClean';CAND='ARTHUR_EMG_RevA_Cost_Phase3B5A_U503SupplyCandidate'
def sha(f):return hashlib.sha256((D/f).read_bytes()).hexdigest()
assert sha(BASE+'.kicad_pcb')=='38c89f12dec3ad741a90148dd5a72faacc2613daf31cc721dbdca1e9dd2cefa5'
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));b.BuildConnectivity();c=b.GetConnectivity()
def uid(o):return o.m_Uuid.AsString()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()}
connectivity={k:{'net':x.GetNetname(),'pads':sorted({k}|{t.GetParentFootprint().GetReference()+'.'+t.GetNumber() for t in c.GetConnectedItems(x) if isinstance(t,p.PAD)}),'zones':sorted({uid(t) for t in c.GetConnectedItems(x) if isinstance(t,p.ZONE)})} for k,x in pads.items() if x.GetNetCode()}
protected={f.name:sha(f.name) for f in D.iterdir() if f.is_file() and ('Phase3B' in f.name or 'phase3b' in f.name or 'PHASE3B' in f.name or f.name=='ARTHUR_EMG_RevA_Cost.kicad_pcb') and not any(x in f.name for x in ['Phase3B5A','phase3b5a','PHASE3B5A'])}
snap={'protected_file_sha256':protected,'input_sha256':sha(BASE+'.kicad_pcb'),'all_pad_connectivity':connectivity,'original_copper':[{'uuid':uid(t),'net':t.GetNetname(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'layer':b.GetLayerName(t.GetLayer()),'width_mm':p.ToMM(t.GetWidth(p.F_Cu) if isinstance(t,p.PCB_VIA) else t.GetWidth()),'type':'via' if isinstance(t,p.PCB_VIA) else 'segment'} for t in b.GetTracks()]}
(D/'phase3b5a_u503_supply_baseline_geometry.json').write_text(json.dumps(snap,indent=2))
plan=json.loads((D/'phase3b5a_u503_supply_plane_aware_plan.json').read_text());segments=plan['authority_segments'];vias=plan['authority_vias']+[[46.9,20.5]]
local=[([45.65,20.5],[46.9,20.5],'F.Cu',.4,'U503.4 escape'),([46.9,20.5],[49.3,20.5],'B.Cu',.4,'U503 local branch'),([49.3,20.5],[50.7,20.5],'B.Cu',.3,'short neck between frozen VCM vias'),([50.7,20.5],[52.8,20.5],'B.Cu',.4,'U503 local branch'),([52.8,20.5],[53.0,22.2],'B.Cu',.4,'C503 shared via attachment'),([53.6,21.89],[54.3,21.89],'F.Cu',.4,'R5003 branch'),([54.3,21.89],[54.3,23.99],'F.Cu',.4,'R5003 branch'),([54.3,23.99],[53.6,23.99],'F.Cu',.4,'R5003 branch')]
segments=[dict(s,role='authority attachment') for s in segments]+[{'start':s,'end':e,'layer':l,'width_mm':w,'role':role} for s,e,l,w,role in local]
added=[];net=b.FindNet('AFE_3V0').GetNetCode()
for s in segments:
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s['start']]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in s['end']]));t.SetLayer(p.F_Cu if s['layer']=='F.Cu' else p.B_Cu);t.SetWidth(p.FromMM(s['width_mm']));t.SetNetCode(net);b.Add(t);added.append(dict(s,uuid=uid(t),type='segment',length_mm=p.ToMM(t.GetLength())))
for v in vias:
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetViaType(p.VIATYPE_THROUGH);t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetNetCode(net);b.Add(t);added.append({'uuid':uid(t),'type':'via','position':v,'diameter_mm':.55,'drill_mm':.3})
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
p.SaveBoard(str(D/(CAND+'.kicad_pcb')),b)
(D/'phase3b5a_u503_supply_added.json').write_text(json.dumps(added,indent=2))
print('Added',len(segments),'segments,',len(vias),'standard through-vias')
