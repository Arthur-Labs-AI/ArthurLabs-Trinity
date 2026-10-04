import pcbnew as p,pathlib,json,math,heapq,collections
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5E_VCMExceptionClean.kicad_pcb'));net=b.FindNet('AFE_3V0').GetNetCode()
pads={f.GetReference()+'.'+x.GetNumber():x for f in b.GetFootprints() for x in f.Pads()};items=list(b.GetTracks())+list(pads.values());allowedpads=['C502.2','C4006.1','U4002.5','U503.4','C503.2','R5003.2']
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(o):return o.m_Uuid.AsString()
allowedids={uid(pads[k]) for k in allowedpads}|{uid(t) for t in b.GetTracks() if t.GetNetname()=='AFE_3V0' and t.GetLayer()==p.F_Cu and not isinstance(t,p.PCB_VIA)}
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
step=.1;start=(307,45,0);end=(536,219,0)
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
   l=layers[q[2]];t=track((q[0]*step,q[1]*step),(q[0]*step,q[1]*step),l);shape=t.GetEffectiveShape(l);cache[q]=groundhit([q[0]*step,q[1]*step],l) and not any(p.SHAPE.Collide(shape,s,p.FromMM(.215)) for s in spatial[l].get(q[:2],[]))
 return cache[q]
def vlegal(q):
 q=q[:2]
 if q not in vcache:
  if not bounds(q):vcache[q]=False
  else:
   t=p.PCB_VIA(b);t.SetPosition(p.VECTOR2I(p.FromMM(q[0]*step),p.FromMM(q[1]*step)));t.SetWidth(p.FromMM(.55));t.SetDrill(p.FromMM(.3));t.SetLayerPair(p.F_Cu,p.B_Cu);shape=t.GetEffectiveShape(p.F_Cu)
   vcache[q]=not any(p.SHAPE.Collide(shape,s,p.FromMM(.215)) for l in layers for s in spatial[l].get(q,[])) and not any(p.SHAPE.Collide(shape,s,0) for s in padspatial.get(q,[]))
 return vcache[q]
assert legal(start) and legal(end)
g={start:0};parents={};heap=[(math.dist(start[:2],end[:2]),0,start)]
while heap:
 _,cost,q=heapq.heappop(heap)
 if cost!=g[q]:continue
 if q==end:break
 for dx,dy in [(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1),(0,0)]:
  r=(q[0]+dx,q[1]+dy,1-q[2] if dx==dy==0 else q[2]);vc=dx==dy==0
  if not legal(r) or (vc and not vlegal(q)) or (dx and dy and (not legal((q[0]+dx,q[1],q[2])) or not legal((q[0],q[1]+dy,q[2])))):continue
  value=cost+(40 if vc else math.hypot(dx,dy))
  if value<g.get(r,float('inf')):g[r]=value;parents[r]=q;heapq.heappush(heap,(value+math.dist(r[:2],end[:2]),value,r))
else:raise RuntimeError('no multi-layer path')
path=[end]
while path[-1]!=start:path.append(parents[path[-1]])
path=list(reversed(path));runs=[];vias=[];run=[path[0]]
for q in path[1:]:
 if q[2]!=run[-1][2]:runs.append(run);vias.append([round(q[0]*step,4),round(q[1]*step,4)]);run=[q]
 else:run.append(q)
runs.append(run);segments=[]
for run in runs:
 layer=layers[run[0][2]];coords=[[round(q[0]*step,4),round(q[1]*step,4)] for q in run];i=0
 while i<len(coords)-1:
  for j in range(len(coords)-1,i,-1):
   if not hits(track(coords[i],coords[j],layer)) and groundpath(coords[i],coords[j],layer):
    segments.append({'start':coords[i],'end':coords[j],'layer':b.GetLayerName(layer),'width_mm':.4});i=j;break
  else:raise RuntimeError('no clear smoothed edge')
segments[0]['start']=[30.71,4.5];segments[-1]['end']=[53.6,21.89]
assert all(not hits(track(s['start'],s['end'],p.F_Cu if s['layer']=='F.Cu' else p.B_Cu)) for s in segments)
r={'authority_segments':segments,'authority_vias':vias,'authority_length_mm':sum(math.dist(s['start'],s['end']) for s in segments)}
(D/'phase3b5a_u503_supply_plane_aware_plan.json').write_text(json.dumps(r,indent=2));print(json.dumps(r,indent=2))
