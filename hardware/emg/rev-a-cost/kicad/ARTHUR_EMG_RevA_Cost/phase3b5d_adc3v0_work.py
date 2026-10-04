import pcbnew as p,pathlib,json,hashlib,shutil,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;BASE='ARTHUR_EMG_RevA_Cost_Phase3B5C_ClampRailClean';CAND='ARTHUR_EMG_RevA_Cost_Phase3B5D_ADC3V0Candidate'
def sha(f):return hashlib.sha256((D/f).read_bytes()).hexdigest()
assert sha(BASE+'.kicad_pcb')=='a2d6172651e884521db27631c453cfad8d149189ffdd5d66fa7a59867f80c8ed'
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));b.BuildConnectivity();c=b.GetConnectivity()
def uid(o):return o.m_Uuid.AsString()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()}
connectivity={k:{'net':x.GetNetname(),'pads':sorted({k}|{t.GetParentFootprint().GetReference()+'.'+t.GetNumber() for t in c.GetConnectedItems(x) if isinstance(t,p.PAD)}),'zones':sorted({uid(t) for t in c.GetConnectedItems(x) if isinstance(t,p.ZONE)})} for k,x in pads.items() if x.GetNetCode()}
protected={f.name:sha(f.name) for f in D.iterdir() if f.is_file() and ('Phase3B' in f.name or 'phase3b' in f.name or 'PHASE3B' in f.name or f.name=='ARTHUR_EMG_RevA_Cost.kicad_pcb') and not any(x in f.name for x in ['Phase3B5D','phase3b5d','PHASE3B5D'])}
snap={'protected_file_sha256':protected,'input_sha256':sha(BASE+'.kicad_pcb'),'all_pad_connectivity':connectivity,'original_copper':[{'uuid':uid(t),'net':t.GetNetname(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'layer':b.GetLayerName(t.GetLayer()),'width_mm':p.ToMM(t.GetWidth(p.F_Cu) if isinstance(t,p.PCB_VIA) else t.GetWidth()),'type':'via' if isinstance(t,p.PCB_VIA) else 'segment'} for t in b.GetTracks()]}
(D/'phase3b5d_adc3v0_baseline_geometry.json').write_text(json.dumps(snap,indent=2))
plan=json.loads((D/'phase3b5d_adc3v0_selected_plan.json').read_text());segments=plan['segments'];vias=plan['vias']
added=[];net=b.FindNet('AFE_3V0').GetNetCode()
for s in segments:
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s['start']]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in s['end']]));t.SetLayer(p.F_Cu if s['layer']=='F.Cu' else p.B_Cu);t.SetWidth(p.FromMM(s['width_mm']));t.SetNetCode(net);b.Add(t);added.append(dict(s,uuid=uid(t),type='segment',length_mm=p.ToMM(t.GetLength())))
for v in vias:
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetViaType(p.VIATYPE_THROUGH);t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetNetCode(net);b.Add(t);added.append({'uuid':uid(t),'type':'via','position':v,'role':'ADC authority attachment','diameter_mm':.55,'drill_mm':.3})
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
p.SaveBoard(str(D/(CAND+'.kicad_pcb')),b)
(D/'phase3b5d_adc3v0_added.json').write_text(json.dumps(added,indent=2))
print('Added',len(segments),'segments,',len(vias),'standard through-vias')
