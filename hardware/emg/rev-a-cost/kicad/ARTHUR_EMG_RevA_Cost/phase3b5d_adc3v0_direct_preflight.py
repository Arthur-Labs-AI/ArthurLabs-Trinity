import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5C_ClampRailClean.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values());allowedpads=['C502.2','C4006.1','U4002.5','U503.4','C503.2','R5003.2','U501.4','U502.4','C501.2']
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(o):return o.m_Uuid.AsString()
b.BuildConnectivity();connected=b.GetConnectivity().GetConnectedItems(pads['C502.2']);authorityids={uid(t) for t in connected}|{uid(pads['C502.2'])};localids={uid(t) for t in b.GetConnectivity().GetConnectedItems(pads['U6001.1'])}|{uid(pads['U6001.1'])};allowedids=authorityids|localids
def track(s,e,l,w=.4):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in e]));t.SetWidth(p.FromMM(w));t.SetLayer(l);t.SetNetCode(net);return t
layers=[p.F_Cu,p.B_Cu]
obstacles={l:[(o,o.GetEffectiveShape(l)) for o in items if uid(o) not in allowedids and o.GetLayerSet().Contains(l)] for l in layers}
def hits(t):return [(o.GetNetname(),xy(o.GetPosition())) for l in layers if t.GetLayerSet().Contains(l) for o,s in obstacles[l] if p.SHAPE.Collide(t.GetEffectiveShape(l),s,p.FromMM(.2))]

def via(v):
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetNetCode(net);return t
for source in [[18,1.6],[21.1,1.6],[13,3.6],[8.4,5.5],[29,1.7],[32.4,21.9]]:
 for target in [[18.875,8.6],[19.49,11.45]]:print('DIRECT B',source,target,hits(track(source,target,p.B_Cu)))
for source in [[27.15,8.1],[28.5,8.05]]:
 for target in [[18.875,9.85],[19.49,11.4]]:print('DIRECT F',source,target,hits(track(source,target,p.F_Cu)))
