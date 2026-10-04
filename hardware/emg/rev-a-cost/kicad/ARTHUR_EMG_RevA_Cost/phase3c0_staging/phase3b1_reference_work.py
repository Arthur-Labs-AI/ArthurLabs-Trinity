import pcbnew as p, json, hashlib, pathlib
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent
P=D/'ARTHUR_EMG_RevA_Cost.kicad_pcb'
b=p.LoadBoard(str(P))
def xy(v): return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(i): return i.m_Uuid.AsString()
def track(t):
 d={'uuid':uid(t),'net':t.GetNetname(),'type':t.GetClass(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'width':p.ToMM(t.GetWidth(p.F_Cu) if isinstance(t,p.PCB_VIA) else t.GetWidth()),'layers':t.GetLayerSet().FmtBin()}
 if isinstance(t,p.PCB_VIA): d['drill']=p.ToMM(t.GetDrillValue())
 return d
def groups(board):
 board.BuildConnectivity(); c=board.GetConnectivity(); result={}
 for fp in board.GetFootprints():
  for pad in fp.Pads():
   if not pad.GetNetCode():continue
   key=fp.GetReference()+'.'+pad.GetNumber()
   result[key]=sorted({x.GetParentFootprint().GetReference()+'.'+x.GetNumber() for x in c.GetConnectedItems(pad) if isinstance(x,p.PAD)})
 return result
snapshot={'production_sha256':hashlib.sha256(P.read_bytes()).hexdigest(),'tracks':[track(t) for t in b.GetTracks()],'connectivity':groups(b)}
(D/'phase3b1_reference_baseline_geometry.json').write_text(json.dumps(snapshot,indent=2))
print('SHA',snapshot['production_sha256'])
print('checkpoint equal',P.read_bytes()==(D/'ARTHUR_EMG_RevA_Cost_Phase3A_ThreeNetClean.kicad_pcb').read_bytes())
for fp in b.GetFootprints():
 for pad in fp.Pads():
  pos=xy(pad.GetPosition())
  if 41<pos[0]<55 and 16<pos[1]<27:
   print(fp.GetReference(),pad.GetNumber(),pad.GetNetname(),pos,'size',xy(pad.GetSize()),'angle',pad.GetOrientationDegrees(),'layer',pad.GetLayerName())
for t in b.GetTracks():
 if any(41<x<55 and 16<y<27 for x,y in [xy(t.GetStart()),xy(t.GetEnd())]):print('COPPER',track(t))
print('rules',b.GetDesignSettings().m_MinClearance, b.GetDesignSettings().m_TrackMinWidth)
# Candidate changes only. No existing object is edited.
import shutil, uuid
stem='ARTHUR_EMG_RevA_Cost_Phase3B1_ReferenceCandidate'
for suffix in ['.kicad_pro','.kicad_dru']:
 shutil.copyfile(D/('ARTHUR_EMG_RevA_Cost'+suffix),D/(stem+suffix))
N='Net-(U503A-+)'
def add_path(net, pts, width):
 for a,z in zip(pts,pts[1:]):
  t=p.PCB_TRACK(b); t.SetStart(p.VECTOR2I(p.FromMM(a[0]),p.FromMM(a[1])));t.SetEnd(p.VECTOR2I(p.FromMM(z[0]),p.FromMM(z[1])));t.SetWidth(p.FromMM(width));t.SetLayer(p.F_Cu);t.SetNetCode(b.FindNet(net).GetNetCode());b.Add(t)
add_path(N,[(43.1,17.99),(44.55,17.99),(44.55,19.85),(44.55,20.09),(44.55,22.19),(44.55,22.95),(44.69,23.09),(51.68,23.09),(53.6,25.01)],.15)
add_path(N,[(43.1,20.09),(43.34,19.85),(44.55,19.85)],.15)
add_path(N,[(43.1,22.19),(44.55,22.19)],.15)
add_path(N,[(44.55,19.85),(45.65,19.85)],.15)
for y in [19.01,21.11,23.21]:
 vy=20.5 if y==21.11 else y
 pts=[(43.1,y),(43.65,y),(43.85,20.91),(43.85,vy)] if y==21.11 else [(43.1,y),(43.85,y)]
 add_path('GND',pts,.4)
 v=p.PCB_VIA(b);v.SetPosition(p.VECTOR2I(p.FromMM(43.85),p.FromMM(vy)));v.SetWidth(p.FromMM(.55));v.SetDrill(p.FromMM(.3));v.SetViaType(p.VIATYPE_THROUGH);v.SetLayerPair(p.F_Cu,p.B_Cu);v.SetNetCode(b.FindNet('GND').GetNetCode());b.Add(v)
p.SaveBoard(str(D/(stem+'.kicad_pcb')),b)
print('candidate saved')
