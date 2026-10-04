import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5A_U503SupplyClean.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values());allowedpads=['C502.2','C4006.1','U4002.5','U503.4','C503.2','R5003.2','U501.4','U502.4','C501.2']
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(o):return o.m_Uuid.AsString()
b.BuildConnectivity();connected=b.GetConnectivity().GetConnectedItems(pads['C502.2']);authorityids={uid(t) for t in connected}|{uid(pads['C502.2'])};allowedids=authorityids|{uid(pads[k]) for k in ['U501.4','U502.4','C501.2']}
def track(s,e,l,w=.4):
 t=p.PCB_TRACK(b);t.SetStart(p.VECTOR2I(*[p.FromMM(v) for v in s]));t.SetEnd(p.VECTOR2I(*[p.FromMM(v) for v in e]));t.SetWidth(p.FromMM(w));t.SetLayer(l);t.SetNetCode(net);return t
layers=[p.F_Cu,p.B_Cu]
obstacles={l:[(o,o.GetEffectiveShape(l)) for o in items if uid(o) not in allowedids and o.GetLayerSet().Contains(l)] for l in layers}
def hits(t):return [(o.GetNetname(),xy(o.GetPosition())) for l in layers if t.GetLayerSet().Contains(l) for o,s in obstacles[l] if p.SHAPE.Collide(t.GetEffectiveShape(l),s,p.FromMM(.2))]
zones={z.GetLayer():z for z in b.Zones() if not z.GetIsRuleArea()}
def groundhit(point,l):
 il=p.In1_Cu if l==p.F_Cu else p.In2_Cu
 return zones[il].HitTestFilledArea(il,p.VECTOR2I(p.FromMM(point[0]),p.FromMM(point[1])))
def groundpath(s,e,l):
 n=max(1,math.ceil(math.dist(s,e)/.01))
 return all(groundhit([s[0]+(e[0]-s[0])*i/n,s[1]+(e[1]-s[1])*i/n],l) for i in range(n+1))
step=.1;end=(95,81,0)
spatial={l:collections.defaultdict(list) for l in layers};padspatial=collections.defaultdict(list)
def insert(table,o,shape,margin):
 box=o.GetBoundingBox();x0=math.floor(p.ToMM(box.GetLeft())/step-margin);x1=math.ceil(p.ToMM(box.GetRight())/step+margin);y0=math.floor(p.ToMM(box.GetTop())/step-margin);y1=math.ceil(p.ToMM(box.GetBottom())/step+margin)
 for x in range(max(7,x0),min(543,x1)+1):
  for y in range(max(7,y0),min(343,y1)+1):table[(x,y)].append(shape)
for l in layers:
 for o,shape in obstacles[l]:insert(spatial[l],o,shape,6)
for pad in pads.values():
 if pad.GetLayerSet().Contains(p.F_Cu):insert(padspatial,pad,pad.GetEffectiveShape(p.F_Cu),4)
cache={};vcache={}
def bounds(q):return 7<=q[0]<=543 and 7<=q[1]<=343 and not(q[0]>=416 and q[1]<=69)
def legal(q):
 if q not in cache:
  if not bounds(q):cache[q]=False
  else:
   l=layers[q[2]];t=track((q[0]*step,q[1]*step),(q[0]*step,q[1]*step),l);shape=t.GetEffectiveShape(l);cache[q]=not any(p.SHAPE.Collide(shape,s,p.FromMM(.215)) for s in spatial[l].get(q[:2],[]))
 return cache[q]
def vlegal(q):
 q=q[:2]
 if q not in vcache:
  if not bounds(q):vcache[q]=False
  else:
   t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(p.FromMM(q[0]*step),p.FromMM(q[1]*step)));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);shape=t.GetEffectiveShape(p.F_Cu)
   vcache[q]=not any(p.SHAPE.Collide(shape,s,p.FromMM(.215)) for l in layers for s in spatial[l].get(q,[])) and not any(p.SHAPE.Collide(shape,s,0) for s in padspatial.get(q,[]))
 return vcache[q]
print('AUTHORITY COUNT',len(authorityids),'EXISTING AFETRACK IN AUTHORITY',uid(next(t for t in b.GetTracks() if uid(t)=='5e8a4b4c-6c08-4503-a0b3-a5eab99894a6')) in authorityids)
for q in [(291,25,0),(291,25,1),(290,25,0),(290,25,1),(310,20,0),(310,20,1)]:print(q,'legal',legal(q),'via',vlegal(q))
for t in b.GetTracks():
 if isinstance(t,p.PCB_VIA) and xy(t.GetPosition())==[21.85,1.5]:print('3V3VIA',p.ToMM(t.GetWidth(p.B_Cu)))
