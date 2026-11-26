# Offline, read-only. Usage: python3 -B audit_latency.py <provider audit JSON list>. Pairs dispatch/response events per request_id.
import json,collections,sys
from datetime import datetime
a=json.load(open(sys.argv[1]))
def t(s): return datetime.strptime(s.split(' +')[0].ljust(26,'0')[:26] if '.' in s.split(' +')[0] else s.split(' +')[0]+'.000000','%Y-%m-%d %H:%M:%S.%f')
d={};lat=collections.defaultdict(list);ev=[]
for e in a:
  s=e['event'].get('state');rid=e['request_id']
  if s=='dispatch': d[rid]=(t(e['at']),e['operation'])
  elif s in('response','http_error') and rid in d:
    t0,op=d.pop(rid); dt=(t(e['at'])-t0).total_seconds(); lat[op].append(dt); ev.append((t0,t(e['at']),op))
for op,v in lat.items():
  v.sort(); n=len(v); print(op,n,'p50',round(v[n//2],1),'p95',round(v[max(0,int(n*.95)-1)],1),'max',round(v[-1],1),'busy_s',round(sum(v)))
print('first',a[0]['at'],'last',a[-1]['at'])
pts=[]
for s,e,op in ev: pts+= [(s,1),(e,-1)]
pts.sort(); c=m=0; hist=collections.Counter(); prev=None
for tm,x in pts:
  if prev: hist[c]+=(tm-prev).total_seconds()
  c+=x; m=max(m,c); prev=tm
print('max concurrency',m,'time at concurrency',{k:round(v) for k,v in sorted(hist.items())})
for op in lat:
  xs=[x for x in ev if x[2]==op]; print(op,min(x[0] for x in xs),max(x[1] for x in xs))
# gaps: dispatch-to-dispatch idle where nothing in flight
idle=hist.get(0,0); print('idle seconds (no muse request in flight)',round(idle))
