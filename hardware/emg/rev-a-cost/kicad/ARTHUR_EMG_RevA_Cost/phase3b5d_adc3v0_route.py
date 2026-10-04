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
zones={z.GetLayer():z for z in b.Zones() if not z.GetIsRuleArea()}
def groundhit(point,l):
 il=p.In1_Cu if l==p.F_Cu else p.In2_Cu
 return zones[il].HitTestFilledArea(il,p.VECTOR2I(p.FromMM(point[0]),p.FromMM(point[1])))
def groundpath(s,e,l):
 n=max(1,math.ceil(math.dist(s,e)/.01))
 return all(groundhit([s[0]+(e[0]-s[0])*i/n,s[1]+(e[1]-s[1])*i/n],l) for i in range(n+1))
import sys
MODE=sys.argv[1]
step=.1;end=(195,114,1)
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
   l=layers[q[2]];t=track((q[0]*step,q[1]*step),(q[0]*step,q[1]*step),l);shape=t.GetEffectiveShape(l);cache[q]=not any(p.SHAPE.Collide(shape,s,p.FromMM(.23)) for s in spatial[l].get(q[:2],[]))
 return cache[q]
def vlegal(q):
 q=q[:2]
 if q not in vcache:
  if not bounds(q):vcache[q]=False
  else:
   t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(p.FromMM(q[0]*step),p.FromMM(q[1]*step)));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);shape=t.GetEffectiveShape(p.F_Cu)
   vcache[q]=not any(p.SHAPE.Collide(shape,s,p.FromMM(.23)) for l in layers for s in spatial[l].get(q,[])) and not any(p.SHAPE.Collide(shape,s,0) for s in padspatial.get(q,[]))
 return vcache[q]
sources=set()
for t in b.GetTracks():
 if uid(t) not in authorityids:continue
 for l in layers:
  if not t.GetLayerSet().Contains(l):continue
  startxy,endxy=xy(t.GetStart()),xy(t.GetEnd());n=max(1,math.ceil(math.dist(startxy,endxy)/.5))
  for i in range(n+1):
   point=[startxy[j]+(endxy[j]-startxy[j])*i/n for j in range(2)];q=(round(point[0]/step),round(point[1]/step),layers.index(l))
   if q[0]>350:continue
   if legal(q):sources.add(q)
assert sources and legal(end)
g={s:0 for s in sources};parents={};heap=[(math.dist(s[:2],end[:2]),0,s) for s in sources];heapq.heapify(heap)
while heap:
 _,cost,q=heapq.heappop(heap)
 if cost!=g[q]:continue
 if q==end:break
 for dx,dy in [(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1),(0,0)]:
  r=(q[0]+dx,q[1]+dy,1-q[2] if dx==dy==0 else q[2]);vc=dx==dy==0
  if (vc and MODE=='zero') or not legal(r) or (vc and not vlegal(q)) or (dx and dy and (not legal((q[0]+dx,q[1],q[2])) or not legal((q[0],q[1]+dy,q[2])))):continue
  value=cost+((100 if MODE=='fewvias' else 20) if vc else math.hypot(dx,dy))
  if value<g.get(r,float('inf')):g[r]=value;parents[r]=q;heapq.heappush(heap,(value+math.dist(r[:2],end[:2]),value,r))
else:raise RuntimeError('no multi-layer path')
path=[end]
while path[-1] not in sources:path.append(parents[path[-1]])
path=list(reversed(path));runs=[];vias=[];run=[path[0]]
for q in path[1:]:
 if q[2]!=run[-1][2]:runs.append(run);vias.append([round(q[0]*step,4),round(q[1]*step,4)]);run=[q]
 else:run.append(q)
runs.append(run);segments=[]
for run in runs:
 layer=layers[run[0][2]];coords=[[round(q[0]*step,4),round(q[1]*step,4)] for q in run];i=0
 while i<len(coords)-1:
  for j in range(len(coords)-1,i,-1):
   if not hits(track(coords[i],coords[j],layer)):
    segments.append({'start':coords[i],'end':coords[j],'layer':b.GetLayerName(layer),'width_mm':.4});i=j;break
  else:raise RuntimeError('no clear smoothed edge')
segments[-1]['end']=[19.49,11.45]
assert all(not hits(track(s['start'],s['end'],p.F_Cu if s['layer']=='F.Cu' else p.B_Cu)) for s in segments)
r={'authority_segments':segments,'authority_vias':vias,'authority_length_mm':sum(math.dist(s['start'],s['end']) for s in segments)}
(D/f'phase3b5d_adc3v0_{MODE}_plan.json').write_text(json.dumps(r,indent=2));print(json.dumps(r,indent=2))
