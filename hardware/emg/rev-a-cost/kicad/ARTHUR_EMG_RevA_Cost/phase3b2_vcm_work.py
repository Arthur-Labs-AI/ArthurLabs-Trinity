import pcbnew as p, pathlib,json,hashlib,shutil
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent
BASE='ARTHUR_EMG_RevA_Cost_Phase3B1_ReferenceClean';CAND='ARTHUR_EMG_RevA_Cost_Phase3B2_VCMCandidate'
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')))
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(t):return t.m_Uuid.AsString()
b.BuildConnectivity();c=b.GetConnectivity()
pads={f.GetReference()+'.'+pad.GetNumber():pad for f in b.GetFootprints() for pad in f.Pads()}
groups={key:sorted({key}|{x.GetParentFootprint().GetReference()+'.'+x.GetNumber() for x in c.GetConnectedItems(pad) if isinstance(x,p.PAD)}) for key,pad in pads.items() if pad.GetNetname()=='VCM'}
snap={'base_sha256':hashlib.sha256((D/(BASE+'.kicad_pcb')).read_bytes()).hexdigest(),'vcm_groups':groups,'tracks':[{'uuid':uid(t),'net':t.GetNetname(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'layer':b.GetLayerName(t.GetLayer()),'width':p.ToMM(t.GetWidth(p.F_Cu) if isinstance(t,p.PCB_VIA) else t.GetWidth()),'type':t.GetClass()} for t in b.GetTracks()]}
(D/'phase3b2_vcm_baseline_geometry.json').write_text(json.dumps(snap,indent=2))
print('VCM groups before',len({tuple(v) for v in groups.values()}),'hash',snap['base_sha256'])
branches={
 'U503.5':{'attachment':[45.65,19.2],'attachment_description':'Existing F.Cu U503.2 VCM pad; independent inside-body branch','paths':[('F.Cu',[(45.65,19.2),(46.75,19.2),(46.75,21.15),(45.65,21.15)])],'vias':[]},
 'U503.12':{'attachment':[45.65,19.85],'attachment_description':'Existing B.Cu vertical VCM segment at (45.65,19.85)','paths':[('B.Cu',[(45.65,19.85),(50,19.85)]),('F.Cu',[(50,19.85),(51.35,19.85)])],'vias':[(50,19.85)]},
 'U503.10':{'attachment':[45.65,21.225],'attachment_description':'Existing B.Cu VCM trunk junction at (45.65,21.225)','paths':[('B.Cu',[(45.65,21.225),(45.725,21.15),(50,21.15)]),('F.Cu',[(50,21.15),(51.35,21.15)])],'vias':[(50,21.15)]},
 'R5002.1':{'attachment':[45.65,21.225],'attachment_description':'Existing B.Cu VCM trunk junction at (45.65,21.225); separate southeast branch','paths':[('B.Cu',[(45.65,21.225),(47,22.575),(47,24.4)]),('F.Cu',[(47,24.4),(48.0875,24.4)])],'vias':[(47,24.4)]}
}
for endpoint,info in branches.items():
 info['track_uuids']=[];info['via_uuids']=[]
 for layer,pts in info['paths']:
  for a,z in zip(pts,pts[1:]):
   t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(p.FromMM(a[0]),p.FromMM(a[1])));t.SetEnd(p.VECTOR2I(p.FromMM(z[0]),p.FromMM(z[1])));t.SetWidth(p.FromMM(.15));t.SetLayer(p.F_Cu if layer=='F.Cu' else p.B_Cu);t.SetNetCode(b.FindNet('VCM').GetNetCode());b.Add(t);info['track_uuids'].append(uid(t))
 for x,y in info['vias']:
  v=p.PCB_VIA(b);v.SetPosition(p.VECTOR2I(p.FromMM(x),p.FromMM(y)));v.SetWidth(p.FromMM(.55));v.SetDrill(p.FromMM(.3));v.SetViaType(p.VIATYPE_THROUGH);v.SetLayerPair(p.F_Cu,p.B_Cu);v.SetNetCode(b.FindNet('VCM').GetNetCode());b.Add(v);info['via_uuids'].append(uid(v))
for ext in ['.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
p.SaveBoard(str(D/(CAND+'.kicad_pcb')),b)
(D/'phase3b2_vcm_branches.json').write_text(json.dumps(branches,indent=2))
print('candidate saved, only VCM added')
