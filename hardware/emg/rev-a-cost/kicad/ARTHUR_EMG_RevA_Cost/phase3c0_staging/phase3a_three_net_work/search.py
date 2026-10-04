import json,heapq,math,pathlib
import numpy as np
import shapely
from shapely.geometry import Point,LineString,box
from shapely.ops import unary_union
import matplotlib.pyplot as plt
obs=json.load(open('/tmp/arthur_phase3a/obs.json'))
step=.05;x0=18;y0=5.6;nx=721;ny=311
xx,yy=np.meshgrid(x0+np.arange(nx)*step,y0+np.arange(ny)*step);points=shapely.points(xx,yy)

def geom(net,layer='B.Cu',dynamic=[]):
 shapes=[]
 for o in obs+dynamic:
  if o['net']==net:continue
  if o['type']=='track' and o['layer']==layer:shapes.append(LineString([o['a'],o['b']]).buffer(o['w']/2+.1+.225))
  elif o['type']=='via':shapes.append(Point(o['p']).buffer(max(o['size']/2+.1+.225,o['drill']/2+.1+.25)))
  elif o['type']=='pad' and layer in o['layers']:shapes.append(box(*o['rect']).buffer(.325))
 shapes.append(box(41.7,-1,56,5.8));g=unary_union(shapes);return g

def astar(start,end,g):
 
 global _raster_key,_raster_blocked
 key=(id(g),id(points))
 if globals().get('_raster_key')!=key:
  _raster_key=key;_raster_blocked=shapely.intersects(g,points)
 blocked=_raster_blocked
 def grid(p):return (round((p[0]-x0)/step),round((p[1]-y0)/step))
 st,en=grid(start),grid(end)
 if not(0<=st[0]<nx and 0<=st[1]<ny and 0<=en[0]<nx and 0<=en[1]<ny):return None,'bounds'
 if blocked[st[1],st[0]] or blocked[en[1],en[0]]:return None,'blocked endpoint'
 dirs=[(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,1),(1,-1),(-1,-1)]
 q=[(0,0,st)];cost={st:0};prev={};pd={st:(0,0)};expanded=0
 while q:
  _,c,u=heapq.heappop(q)
  if c>cost[u]+1e-9:continue
  if u==en:break
  expanded+=1
  for dx,dy in dirs:
   v=(u[0]+dx,u[1]+dy)
   if not(0<=v[0]<nx and 0<=v[1]<ny) or blocked[v[1],v[0]]:continue
   if dx and dy and (blocked[u[1],v[0]] or blocked[v[1],u[0]]):continue
   nc=c+math.hypot(dx,dy)+(.12 if pd[u]!=(dx,dy) else 0)
   if nc<cost.get(v,1e20):
    cost[v]=nc;prev[v]=u;pd[v]=(dx,dy);heapq.heappush(q,(nc+math.hypot(v[0]-en[0],v[1]-en[1]),nc,v))
 else:return None,f'no path; {expanded} nodes exhausted'
 path=[en]
 while path[-1]!=st:path.append(prev[path[-1]])
 path.reverse();simp=[start]
 for i in range(1,len(path)-1):
  a,b,c=path[i-1:i+2]
  if (b[0]-a[0],b[1]-a[1])!=(c[0]-b[0],c[1]-b[1]):simp.append((round(x0+b[0]*step,4),round(y0+b[1]*step,4)))
 simp.append(end);return simp,f'path {expanded} nodes'

if __name__=='__main__':
 starts={'MCU_CS_N':(24.075,5.95),'MCU_SCLK':(22.775,6.1),'MCU_MOSI':(22.775,6.9)}
 ends={'MCU_CS_N':(49,12.95),'MCU_SCLK':(54,13.35),'MCU_MOSI':(51,14.15)}
 routes={};dyn=[]
 for k,net in enumerate(starts):
  g=geom(net,dynamic=dyn);allpts=[]
  targets=[starts[net],(23-k*.45,19.4+k*.45),(41.8+k*.45,19.4+k*.45),ends[net]]
  for a,b in zip(targets,targets[1:]):
   path,msg=astar(a,b,g);print(net,a,b,msg,flush=True)
   if path is None:break
   allpts+=path if not allpts else path[1:]
  else:
   routes[net]=allpts
   dyn +=[{'type':'track','a':a,'b':b,'w':.2,'net':net,'layer':'B.Cu'} for a,b in zip(allpts,allpts[1:])]
   print(allpts,flush=True);continue
  break
 pathlib.Path('/tmp/arthur_phase3a/search_routes.json').write_text(json.dumps(routes))
 fig,ax=plt.subplots(figsize=(13,8))
 for o in obs:
  if o['type']=='track' and o['layer']=='B.Cu':ax.plot([o['a'][0],o['b'][0]],[o['a'][1],o['b'][1]],color='gray',lw=1)
  elif o['type']=='via':ax.add_patch(plt.Circle(o['p'],o['size']/2,color='gray'))
 for net,pts in routes.items():ax.plot(*zip(*pts),lw=2,label=net)
 ax.set(xlim=(18,54.5),ylim=(21.2,4.5));ax.set_aspect('equal');ax.legend();ax.grid();fig.savefig('/tmp/arthur_phase3a/corridor.png',dpi=130)
