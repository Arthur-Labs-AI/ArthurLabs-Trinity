import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5B_OpAmpSupplyClean.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values());allowedpads=['C502.2','C4006.1','U4002.5','U503.4','C503.2','R5003.2','U501.4','U502.4','C501.2']
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(o):return o.m_Uuid.AsString()
b.BuildConnectivity();connected=b.GetConnectivity().GetConnectedItems(pads['C502.2']);authorityids={uid(t) for t in connected}|{uid(pads['C502.2'])};allowedids=authorityids|{uid(pads[k]) for k in ['D101.2','D102.2']}
def track(s,e,l,w=.4):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in e]));t.SetWidth(p.FromMM(w));t.SetLayer(l);t.SetNetCode(net);return t
layers=[p.F_Cu,p.B_Cu]
obstacles={l:[(o,o.GetEffectiveShape(l)) for o in items if uid(o) not in allowedids and o.GetLayerSet().Contains(l)] for l in layers}
def hits(t):return [(o.GetNetname(),xy(o.GetPosition())) for l in layers if t.GetLayerSet().Contains(l) for o,s in obstacles[l] if p.SHAPE.Collide(t.GetEffectiveShape(l),s,p.FromMM(.2))]

def via(v):
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetNetCode(net);return t
t=track([2.2125,24],[3,25],p.B_Cu)
for l in layers:
 if not t.GetLayerSet().Contains(l):continue
 for o,shape in obstacles[l]:
  if p.SHAPE.Collide(t.GetEffectiveShape(l),shape,p.FromMM(.2)):print('HITDETAIL',type(o),uid(o),o.GetNetname(),xy(o.GetPosition()),xy(o.GetStart()) if isinstance(o,p.PCB_TRACK) else '',xy(o.GetEnd()) if isinstance(o,p.PCB_TRACK) else '',b.GetLayerName(l))
print('LAYERS',p.F_Cu,p.B_Cu,t.GetLayerSet().FmtBin())
