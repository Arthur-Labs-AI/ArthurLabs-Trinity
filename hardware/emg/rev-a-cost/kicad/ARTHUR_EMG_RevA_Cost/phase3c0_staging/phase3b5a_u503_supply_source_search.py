import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5E_VCMExceptionClean.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values())
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def track(s,e,l,w=.4):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in e]));t.SetWidth(p.FromMM(w));t.SetLayer(l);t.SetNetCode(net);return t
obstacles={l:[(o,o.GetEffectiveShape(l)) for o in items if o.GetNetCode()!=net and o.GetLayerSet().Contains(l)] for l in [p.F_Cu,p.B_Cu,p.In1_Cu,p.In2_Cu]}
def hits(t):return [(o.GetNetname(),xy(o.GetPosition())) for l in obstacles if t.GetLayerSet().Contains(l) for o,s in obstacles[l] if p.SHAPE.Collide(t.GetEffectiveShape(l),s,p.FromMM(.2))]
def via(v):
 t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(*[p.FromMM(x) for x in v]));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);t.SetNetCode(net);return t
legalvia=[]
for ix in range(300,341):
 for iy in range(30,61):
  v=[ix/10,iy/10];t=via(v)
  if hits(t) or any(p.SHAPE.Collide(t.GetEffectiveShape(p.F_Cu),pad.GetEffectiveShape(p.F_Cu),0) for pad in pads.values() if pad.GetLayerSet().Contains(p.F_Cu)):continue
  for key in ['C502.2','C4006.1']:
   pos=xy(pads[key].GetPosition())
   if not hits(track(pos,v,p.F_Cu)):legalvia.append((math.dist(pos,v),key,v))
print(sorted(legalvia)[:30])
