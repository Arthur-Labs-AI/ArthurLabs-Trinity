import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5C_ClampRailCandidate.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values());allowedpads=['C502.2','C4006.1','U4002.5','U503.4','C503.2','R5003.2','U501.4','U502.4','C501.2']
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(o):return o.m_Uuid.AsString()
b.BuildConnectivity();connected=b.GetConnectivity().GetConnectedItems(pads['C502.2']);authorityids={uid(t) for t in connected}|{uid(pads['C502.2'])};allowedids=authorityids|{uid(pads[k]) for k in ['D201.2','D202.2']}
def track(s,e,l,w=.4):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in e]));t.SetWidth(p.FromMM(w));t.SetLayer(l);t.SetNetCode(net);return t
layers=[p.F_Cu,p.B_Cu]
obstacles={l:[(o,o.GetEffectiveShape(l)) for o in items if uid(o) not in allowedids and o.GetLayerSet().Contains(l)] for l in layers}
def hits(t):return [(o.GetNetname(),xy(o.GetPosition())) for l in layers if t.GetLayerSet().Contains(l) for o,s in obstacles[l] if p.SHAPE.Collide(t.GetEffectiveShape(l),s,p.FromMM(.2))]

def via(v):
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetNetCode(net);return t
bp=[[32.4,21.9],[32.4,25.5],[19.2,25.5]]
fp=[([12.9625,24.75],[12.9625,25.5]),([12.9625,25.5],[19.2,25.5]),([17.1625,24.75],[17.1625,25.5])]
for s,e in zip(bp,bp[1:]):print('C2 B',s,e,hits(track(s,e,p.B_Cu)))
for s,e in fp:print('C2 F',s,e,hits(track(s,e,p.F_Cu)))
print('C2 VIA',hits(via([19.2,25.5])))
