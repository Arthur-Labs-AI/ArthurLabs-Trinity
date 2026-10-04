import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5A_U503SupplyClean.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values());allowedpads=['C502.2','C4006.1','U4002.5','U503.4','C503.2','R5003.2','U501.4','U502.4','C501.2']
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(o):return o.m_Uuid.AsString()
allowedids={uid(pads[k]) for k in allowedpads}|{uid(t) for t in b.GetTracks() if t.GetNetname()=='AFE_3V0' and (not isinstance(t,p.PCB_VIA) or xy(t.GetPosition()) not in [[18.875,8.6],[19.49,11.45]]) and not (t.GetLayer()==p.B_Cu and xy(t.GetStart())[0]==18.875)}
def track(s,e,l,w=.4):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in e]));t.SetWidth(p.FromMM(w));t.SetLayer(l);t.SetNetCode(net);return t
layers=[p.F_Cu,p.B_Cu]
obstacles={l:[(o,o.GetEffectiveShape(l)) for o in items if uid(o) not in allowedids and o.GetLayerSet().Contains(l)] for l in layers}
def hits(t):return [(o.GetNetname(),xy(o.GetPosition())) for l in layers if t.GetLayerSet().Contains(l) for o,s in obstacles[l] if p.SHAPE.Collide(t.GetEffectiveShape(l),s,p.FromMM(.2))]

def via(v):
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetNetCode(net);return t
for s,e in [([27.15,8.1],[29.3,8.1]),([10.65,8.1],[11.9,8.1]),([10.65,8.1],[9.3,8.1]),([9.3,8.1],[9.3,7.59]),([9.3,7.59],[8.7,7.59]),([10.65,8.1],[8.7,7.59])]:print('F TEST',s,e,hits(track(s,e,p.F_Cu)))
for v in [[11.9,8.1],[28.4,8.1],[29.3,8.1],[30.7,12],[30.7,13],[9.3,7.59]]:print('VIA TEST',v,hits(via(v)))
for s,e in [([30.7,12],[11.9,8.1]),([30.7,13],[11.9,8.1])]:print('B TEST',s,e,hits(track(s,e,p.B_Cu)))
