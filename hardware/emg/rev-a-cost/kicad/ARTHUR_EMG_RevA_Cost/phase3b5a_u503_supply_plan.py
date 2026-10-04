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
for v in [(31.8,5.3),(46.9,20.5),(52.8,21.89)]:print('VIA',v,hits(via(v)))
segments=[([30.71,4.5],[31.8,5.3],p.F_Cu),([45.65,20.5],[46.9,20.5],p.F_Cu),([46.9,20.5],[49.3,20.5],p.B_Cu),([50.7,20.5],[52.8,20.5],p.B_Cu),([52.8,20.5],[52.8,21.89],p.B_Cu),([52.8,21.89],[53.6,21.89],p.F_Cu),([53.6,21.89],[54.4,21.89],p.F_Cu),([54.4,21.89],[54.4,23.99],p.F_Cu),([54.4,23.99],[53.6,23.99],p.F_Cu)]
for s,e,l in segments:print('TRACE',s,e,b.GetLayerName(l),hits(track(s,e,l)))
print('NECK',hits(track([49.3,20.5],[50.7,20.5],p.B_Cu,.3)))
# A* shortest legal B.Cu corridor for the authority feed; exact copper checks at 0.1 mm grid.
step=.1;start=(307,45);end=(528,219);layer=p.F_Cu
spatial=collections.defaultdict(list)
for o,shape in obstacles[layer]:
 box=o.GetBoundingBox();x0=math.floor(p.ToMM(box.GetLeft())/step-5);x1=math.ceil(p.ToMM(box.GetRight())/step+5);y0=math.floor(p.ToMM(box.GetTop())/step-5);y1=math.ceil(p.ToMM(box.GetBottom())/step+5)
 for x in range(max(5,x0),min(545,x1)+1):
  for y in range(max(5,y0),min(345,y1)+1):spatial[(x,y)].append(shape)
cache={}
def legal(q):
 if q not in cache:
  if not(6<=q[0]<=544 and 6<=q[1]<=344) or (q[0]>=416 and q[1]<=69):cache[q]=False
  else:
   t=track((q[0]*step,q[1]*step),(q[0]*step,q[1]*step),layer);shape=t.GetEffectiveShape(layer);cache[q]=not any(p.SHAPE.Collide(shape,s,p.FromMM(.215)) for s in spatial.get(q,[]))
 return cache[q]
assert legal(start) and legal(end)
g={start:0};parents={};heap=[(math.dist(start,end),0,start)]
while heap:
 _,cost,q=heapq.heappop(heap)
 if cost!=g[q]:continue
 if q==end:break
 for dx,dy in [(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)]:
  r=(q[0]+dx,q[1]+dy)
  if not legal(r) or (dx and dy and (not legal((q[0]+dx,q[1])) or not legal((q[0],q[1]+dy)))):continue
  value=cost+math.hypot(dx,dy)
  if value<g.get(r,float('inf')):g[r]=value;parents[r]=q;heapq.heappush(heap,(value+math.dist(r,end),value,r))
else:raise RuntimeError('no authority feed path')
path=[end]
while path[-1]!=start:path.append(parents[path[-1]])
path=list(reversed(path));path=[[round(q[0]*step,4),round(q[1]*step,4)] for q in path]
# Visibility smoothing accepts only exact fully clear trace shapes.
short=[path[0]];i=0
while i<len(path)-1:
 for j in range(len(path)-1,i,-1):
  if not hits(track(path[i],path[j],layer)):short.append(path[j]);i=j;break
 else:raise RuntimeError('grid edge failed exact shape check')
print('AUTHORITY FEED',short,'LENGTH',sum(math.dist(s,e) for s,e in zip(short,short[1:])))
(D/'phase3b5a_u503_supply_plan.json').write_text(json.dumps({'authority_feed_FCu':short,'segments':[{'start':s,'end':e,'layer':b.GetLayerName(l)} for s,e,l in segments],'vias':[[46.9,20.5],[52.8,21.89]]},indent=2))
