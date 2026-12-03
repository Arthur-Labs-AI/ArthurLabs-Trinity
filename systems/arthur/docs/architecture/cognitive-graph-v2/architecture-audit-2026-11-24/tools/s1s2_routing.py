# Offline, read-only. Usage: python3 -B s1s2_routing.py <COPY of remediation-review-final arthur.db> <cleanroom snapshot cg2_semantic_observations.json> <output.json>
# Never point it at a live profile database; copy the database (and -wal) first.
import sqlite3,json,collections,math,sys
def out(j):
  if not j: return None
  v=j['judgement']['verdict']; d=v.get('detail') or {}
  return (d.get('kind') or d.get('outcome') or v.get('state'))+(('/'+d['direction']) if d.get('direction') else '')
def load(db,pid):
  c=sqlite3.connect(db); R=[]
  for pl,cid in c.execute("select o.payload,o.candidate_id from cg2_semantic_observations o join cg2_semantic_runs r on r.id=o.run_id where r.project_id=?",(pid,)):
    p=json.loads(pl); one=p.get('one'); two=p.get('two')
    if not one or 'drex_scores' not in one: continue
    R.append(dict(cid=cid,s1=out(one),s2=out(two),pn=one['drex_scores']['probabilities'].get('no_relation',0),m=one['drex_scores']['margin'],eff=out(p.get('effective'))))
  return R
def cw(k,n):  # one-sided 95% upper (Clopper-Pearson) approx via beta inversion by bisection
  if n==0: return float('nan')
  from math import comb
  lo,hi=k/n,1.0
  for _ in range(60):
    mid=(lo+hi)/2; cdf=sum(comb(n,i)*mid**i*(1-mid)**(n-i) for i in range(k+1))
    if cdf>0.05: lo=mid
    else: hi=mid
  return hi
sets={'muse_full_1289':load(sys.argv[1],'6e434e5e-8c40-4d3b-90f3-7661ee12f677'),
      'luna_782':load(sys.argv[1],'c91bdaf6-3b9c-4881-89bd-a0587e3b3f3a')}
o=json.load(open(sys.argv[2]))
cr=[]
for x in o:
  p=x['payload']; one=p.get('one'); two=p.get('two')
  if not one or 'drex_scores' not in one: continue
  cr.append(dict(cid=x['candidate_id'],s1=out(one),s2=out(two),pn=one['drex_scores']['probabilities'].get('no_relation',0),m=one['drex_scores']['margin'],eff=out(p.get('effective'))))
sets['cleanroom_373']=cr
json.dump(sets,open(sys.argv[3],'w'))
for name,R in sets.items():
  R2=[r for r in R if r['s2']]
  neg=[r for r in R2 if r['s1']=='no_relation']
  print(f"\n== {name}: S1 rows {len(R)}, with S2 {len(R2)}, S1 negatives {len(neg)}, S1 positives {len(R2)-len(neg)}")
  for t in [0.5,0.8,0.9,0.95,0.97,0.98,0.99]:
    sel=[r for r in neg if r['pn']>=t]; fl=[r for r in sel if r['s2']!='no_relation']
    print(f"  p(no_rel)>={t}: n={len(sel)} ({len(sel)/max(1,len(R2)):.0%} of S2 calls) S2-disagree={len(fl)} upper95={cw(len(fl),len(sel)):.3%}")
  pos=[r for r in R2 if r['s1']!='no_relation']
  print('  S1 pos exact-agree', sum(r['s1']==r['s2'] for r in pos),'/',len(pos))
