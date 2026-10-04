import sys,json,pathlib,math,heapq
sys.path.insert(0,'/tmp/arthur_phase3a');import search as q
import numpy as np,shapely
from shapely.ops import unary_union
names=['MCU_CS_N','MCU_SCLK','MCU_MOSI'];starts={'MCU_CS_N':(24.075,5.95),'MCU_SCLK':(22.775,6.1),'MCU_MOSI':(22.775,6.9)}
ends={'MCU_CS_N':(49,12.95),'MCU_SCLK':(54,13.35),'MCU_MOSI':(51,14.15)}
front={'MCU_CS_N':[(24.075,4.15),(24.075,5.95)],'MCU_SCLK':[(22.775,4.15),(22.775,6.1)],'MCU_MOSI':[(21.475,4.15),(21.475,5.6),(22.775,6.9)]}
dyn=[{'type':'track','a':a,'b':b,'w':.2,'net':n,'layer':'F.Cu'} for n,pts in front.items() for a,b in zip(pts,pts[1:])]
result={'front':front,'routes':{},'extra_vias':{}}

def local(net,start,end):
 x0=16;y0=2.8;nx=201;ny=193;step=.05
 xx,yy=np.meshgrid(x0+np.arange(nx)*step,y0+np.arange(ny)*step);pts=shapely.points(xx,yy)
 gs=[q.geom(net,l,dyn) for l in ['B.Cu','F.Cu']]
 blocked=[shapely.intersects(g,pts) for g in gs];sw=shapely.intersects(unary_union([g.buffer(.15) for g in gs]),pts)
 def gr(p):return (round((p[0]-x0)/step),round((p[1]-y0)/step))
 st=gr(start);en=(*gr(end),0);pq=[];cost={};prev={};pd={}
 for l in [0,1]:
  u=(*st,l)
  if not blocked[l][st[1],st[0]]:cost[u]=0;pd[u]=(0,0);heapq.heappush(pq,(0,0,u))
 dirs=[(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,1),(1,-1),(-1,-1)];expanded=0
 while pq:
  _,c,u=heapq.heappop(pq)
  if c>cost[u]+1e-9:continue
  if u==en:break
  expanded+=1
  moves=[]
  for dx,dy in dirs:
   x,y,l=u[0]+dx,u[1]+dy,u[2]
   if not(0<=x<nx and 0<=y<ny) or blocked[l][y,x]:continue
   if dx and dy and (blocked[l][u[1],x] or blocked[l][y,u[0]]):continue
   moves.append(((x,y,l),math.hypot(dx,dy)+(.15 if pd[u]!=(dx,dy) else 0),(dx,dy)))
  if not sw[u[1],u[0]]:moves.append(((u[0],u[1],1-u[2]),25,(0,0)))
  for v,dc,d in moves:
   nc=c+dc
   if nc<cost.get(v,1e20):cost[v]=nc;prev[v]=u;pd[v]=d;heapq.heappush(pq,(nc+math.hypot(v[0]-en[0],v[1]-en[1]),nc,v))
 else: print('LOCAL FAIL',net,expanded,flush=True);return None,None
 path=[en]
 while path[-1] in prev:path.append(prev[path[-1]])
 path.reverse();segs=[];vias=[]
 def xy(u):return (round(x0+u[0]*step,4),round(y0+u[1]*step,4))
 # compress direction runs, exact start handled below
 anchor=start;layer=path[0][2];direction=None
 for i in range(1,len(path)):
  a,b=path[i-1],path[i]
  if b[2]!=a[2]:
   at=xy(a)
   if anchor!=at:segs.append((anchor,at,'B.Cu' if layer==0 else 'F.Cu'))
   vias.append(at);anchor=at;layer=b[2];direction=None;continue
  d=(b[0]-a[0],b[1]-a[1])
  if direction is not None and d!=direction:
   at=xy(a)
   if anchor!=at:segs.append((anchor,at,'B.Cu' if layer==0 else 'F.Cu'))
   anchor=at
  direction=d
 if anchor!=end:segs.append((anchor,end,'B.Cu' if layer==0 else 'F.Cu'))
 print('LOCAL',net,'nodes',expanded,'vias',vias,'segs',segs,flush=True);return segs,vias

for k,net in enumerate(names):
 bottom=(23.45-k*.45 if k<2 else 22.2,12)
 segs,vias=local(net,starts[net],bottom)
 if segs is None:raise SystemExit('local failed')
 result['routes'][net]=segs;result['extra_vias'][net]=vias
 dyn +=[{'type':'via','p':v,'size':.5,'drill':.3,'net':net} for v in vias]
 dyn +=[{'type':'track','a':a,'b':b,'w':.2,'net':net,'layer':l} for a,b,l in segs]
 targets=[bottom,(23-k*.45,19.4+k*.45),(41.8+k*.45,19.4+k*.45),(41.8+k*.45,14.2+k*.6),(43.05+k*.45,12.95+k*.6),ends[net]]
 g=q.geom(net,dynamic=dyn)
 for a,b in zip(targets,targets[1:]):
  pts,msg=q.astar(a,b,g);print('SOUTH',net,msg,flush=True)
  if pts is None:raise SystemExit('south failed')
  for x,y in zip(pts,pts[1:]):
   result['routes'][net].append((x,y,'B.Cu'));dyn.append({'type':'track','a':x,'b':y,'w':.2,'net':net,'layer':'B.Cu'})
 pathlib.Path('/tmp/arthur_phase3a/multilocal_partial.json').write_text(json.dumps(result))
pathlib.Path('/tmp/arthur_phase3a/multilocal_routes.json').write_text(json.dumps(result))
