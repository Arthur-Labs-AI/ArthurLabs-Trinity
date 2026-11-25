import json,pathlib,collections,itertools,math
import argparse
ap=argparse.ArgumentParser();ap.add_argument('--work',type=pathlib.Path,required=True);ap.add_argument('--out',type=pathlib.Path,required=True);args=ap.parse_args()
B=args.work;out=args.out;corpus=json.load(open(B/'corpus.json'));obs=[r['payload'] for r in json.load(open(B/'cg2_semantic_observations.json'))];rels=[r['payload'] for r in json.load(open(B/'cg2_claim_relations.json'))];refs=json.load(open(out/'reference.json'));replay=json.load(open(B/'replay-results.json'))
ids={k['id']:f"{r['number']}.{j}" for r in corpus for j,k in enumerate(r['payload']['claims'],1)};bylabel={v:k for k,v in ids.items()};num={r['object_id']:r['number'] for r in corpus}
def key(a,b):return tuple(sorted([a,b]))
def label(o,stage):
 j=(o.get(stage) or {}).get('judgement',{}).get('verdict',{});d=j.get('detail',{});return d if j.get('state')=='classified' else {'outcome':j.get('state','unresolved')}
observed={key(ids[o['input']['pair']['a']],ids[o['input']['pair']['b']]):o for o in obs};edges={key(ids[r['observation']['input']['pair']['a']],ids[r['observation']['input']['pair']['b']]):r for r in rels}
for ref in refs:
 o=observed.get(key(ref['a'],ref['b']));r=edges.get(key(ref['a'],ref['b']));ref['selected']=bool(o);ref['s1']=label(o,'one') if o else None;ref['s2']=label(o,'two') if o else None;ref['native_status']=r['status'] if r else None;ref['native_reason']=r['reason'] if r else None
 ref['earliest_stop']='candidate_selection' if not o else ('effective_unresolved' if not o.get('effective') else ('S2_no_relation' if label(o,'two').get('outcome')=='no_relation' else ('P4_'+r['reason'] if r else 'effective_unresolved')))
(out/'reference.json').write_text(json.dumps(refs,ensure_ascii=False,indent=2))
print('ref clear')
for r in refs[:14]:print(r['id'],r['a'],r['b'],r['kind'],r['selected'],r['s1'],r['s2'],r['native_reason'])
# Deterministic selection replay over native full ranking.
channels=['semantic_object','semantic_claim','lexical_object','lexical_claim','graph']
def select(r,budget,claim_only=False):
 ranked=r['ranked'];taken=set();counts=collections.Counter()
 def take(i):
  x=ranked[i];p=x['pair'];o=p['other']['object']
  if claim_only and p['focus']['claim'] is None:return
  if len(taken)<budget and counts[o]<8 and i not in taken:taken.add(i);counts[o]+=1
 for ch in channels:
  pool=sorted((x['channels'][ch],i) for i,x in enumerate(ranked) if ch in x['channels'])
  for _,i in pool[:2]:take(i)
 for i in range(len(ranked)):take(i)
 return [ranked[i] for i in sorted(taken)]
scenarios={}
for name,cap,only in [('default',None,False),('claim_slots',None,True),('budget60',60,False),('budget80',80,False),('budget120',120,False)]:
 chosen=[]
 for focus,r in replay['current'].items():
  sel=select(r,cap or r['selected']['final_budget'],only)
  if name=='default':assert sel==r['selected']['candidates']
  chosen+=sel
 pairs={key(ids[x['pair']['focus']['claim']],ids[x['pair']['other']['claim']]) for x in chosen if x['pair']['focus']['claim']}
 ideapairs={key(int(a.split('.')[0]),int(b.split('.')[0])) for a,b in pairs}
 matched=[r['id'] for r in refs[:14] if key(r['a'],r['b']) in pairs]
 scenarios[name]={'unique_claim_pairs':len(pairs),'idea_pairs':len(ideapairs),'selected_slots':len(chosen),'object_slots':sum(x['pair']['focus']['claim'] is None for x in chosen),'source_supported_reference_selected':matched}
print('scenarios',scenarios)
metrics={'source_supported_references':14,'source_supported_selected':sum(r['selected'] for r in refs[:14]),'reference_idea_pairs':len({key(int(r['a'].split('.')[0]),int(r['b'].split('.')[0])) for r in refs[:14]}),'scenarios':scenarios,'s1':dict(collections.Counter(str(label(o,'one')) for o in obs)),'s2':dict(collections.Counter(str(label(o,'two')) for o in obs)),'language':{}}
for lang in ['en/en','bg/bg','bg/en']:
 def lng(o):
  a,b=[int(ids[o['input']['pair'][s]].split('.')[0]) for s in ['a','b']];bg={2,4,7,9,10,12,14,17,19,20,22,24,27,29,32,34,35,37,39};return '/'.join(sorted(['bg' if a in bg else 'en','bg' if b in bg else 'en']))
 os=[o for o in obs if lng(o)==lang];metrics['language'][lang]={'selected':len(os),'s1_positive':sum(label(o,'one').get('outcome')=='relation' for o in os),'s2_positive':sum(label(o,'two').get('outcome')=='relation' for o in os)}
(out/'measurements.json').write_text(json.dumps(metrics,indent=2));print(metrics['language'])
# Complete idea-pair disposition inventory: not an inferred relation label.
import csv
with open(out/'idea-pairs.csv','w') as f:
 w=csv.writer(f);w.writerow(['idea_a','idea_b','selected_claim_pairs','s1_positive','s2_positive','suggested','grounded','deferred','reference_status','earliest_observed_stop'])
 for a,b in itertools.combinations(range(1,41),2):
  os=[o for k,o in observed.items() if key(int(k[0].split('.')[0]),int(k[1].split('.')[0]))==(a,b)];rs=[r for k,r in edges.items() if key(int(k[0].split('.')[0]),int(k[1].split('.')[0]))==(a,b)];ref=[r['status'] for r in refs if key(int(r['a'].split('.')[0]),int(r['b'].split('.')[0]))==(a,b)]
  w.writerow([a,b,len(os),sum(label(o,'one').get('outcome')=='relation' for o in os),sum(label(o,'two').get('outcome')=='relation' for o in os),sum(r['status']=='suggested' for r in rs),sum(r['reason']=='grounded' for r in rs),sum(r['status']=='deferred' for r in rs),'|'.join(sorted(set(ref))) or 'not_adjudicated','no_selected_claim_pair' if not os else ('has_persisted_proposal' if rs else ('unresolved' if any(not o.get('effective') for o in os) else 'effective_no_relation'))])
