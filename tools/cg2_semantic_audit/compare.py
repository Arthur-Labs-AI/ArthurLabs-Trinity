import json,sqlite3,struct,subprocess,pathlib,collections
import argparse
ap=argparse.ArgumentParser();ap.add_argument('--work',type=pathlib.Path,required=True);ap.add_argument('--binary',type=pathlib.Path,required=True);ap.add_argument('--out',type=pathlib.Path,required=True);args=ap.parse_args()
B=args.work; C=sqlite3.connect(B/'snapshot.sqlite'); P='6e434e5e-8c40-4d3b-90f3-7661ee12f677'
corpus=sorted(json.load(open(B/'corpus.json')),key=lambda r:r['object_id']);obs=[x['payload'] for x in json.load(open(B/'cg2_semantic_observations.json'))]
num={r['object_id']:r['number'] for r in corpus}; docs=[]
for r in corpus:
 oid=r['object_id'];rev=r['revision_id']; source=r['source']
 for k in [None]+r['payload']['claims']:
  if k is None:txt=source['title']+'\n'+source['body'];cid=None
  else:
   cid=k['id'];txt=k['statement'];seen=set()
   spans=k['anchors']+k['context']+[q['source'] for q in k['conditions']]+k['quantifiers']+([k['scope']] if k['scope'] else [])+([k['time']['source']] if k['time'] else [])
   for s in spans:
    if s['quote'] not in k['statement'] and s['quote'] not in seen:txt+='\n'+s['quote'];seen.add(s['quote'])
  v=C.execute('select vector from cg2_embeddings where project_id=? and object_id=? and claim_id=?',(P,oid,cid or '')).fetchone()
  assert v and v[0] is not None,(oid,cid)
  docs.append(dict(endpoint=dict(object=oid,revision=rev,claim=cid),text=txt,vector=list(struct.unpack('<1536f',v[0]))))

args.out.mkdir(parents=True,exist_ok=True)
refs=json.load(open(pathlib.Path(__file__).resolve().parents[2]/'docs/architecture/cognitive-graph-v2/semantic-audit-2026-11-23/reference.json'))
ids={k['id']:f"{r['number']}.{j}" for r in corpus for j,k in enumerate(r['payload']['claims'],1)}
key=lambda a,b:tuple(sorted([a,b]))
original={key(ids[o['input']['pair']['a']],ids[o['input']['pair']['b']]) for o in obs}
all_results={};metrics={};new_pairs=set()
for mode in ['legacy','remediated']:
 results={};pairs=set();expansions=0;object_slots=0
 for r in corpus:
  dd=sorted(docs,key=lambda d:(bool(d['endpoint']['claim']),d['endpoint']['object']!=r['object_id'],d['endpoint']['object']))
  payload=dict(docs=dd,focus=r['object_id'],partial=False,legacy=mode=='legacy',selection_only=True)
  value=json.loads(subprocess.check_output([str(args.binary)],input=json.dumps(payload).encode()))
  results[str(r['number'])]=value['selected']
  expansions+=value['selected'].get('diagnostics',{}).get('object_expansions',0)
  for x in value['selected']['candidates']:
   a=x['pair']['focus']['claim'];b=x['pair']['other']['claim']
   if a and b:pairs.add(key(ids[a],ids[b]))
   else:object_slots+=1
 bg={2,4,7,9,10,12,14,17,19,20,22,24,27,29,32,34,35,37,39}
 mixed=sum((int(a.split('.')[0]) in bg)!=(int(b.split('.')[0]) in bg) for a,b in pairs)
 positives=[r['id'] for r in refs if r['status']=='source_supported' and key(r['a'],r['b']) in pairs]
 negatives=[r['id'] for r in refs if r['status']=='negative_control' and key(r['a'],r['b']) in pairs]
 metrics[mode]=dict(unique_claim_pairs=len(pairs),unique_idea_pairs=len({key(int(a.split('.')[0]),int(b.split('.')[0])) for a,b in pairs}),mixed_pairs=mixed,supported_reference=positives,negative_controls=negatives,object_only_slots=object_slots,object_expansion_admissions=expansions,new_vs_historical=len(pairs-original),historical_results_retained=len(original),union_with_historical=len(pairs|original))
 if mode=='remediated':new_pairs=pairs-original
 all_results[mode]=results
for r in refs:
 if r['id'] in ['R02','R03','R04','R07','R13','R14']:assert r['id'] in metrics['remediated']['supported_reference']
(args.out/'retrieval-before-after.json').write_text(json.dumps(metrics,indent=2))
(args.out/'retrieval-traces.json').write_text(json.dumps(all_results,ensure_ascii=False,indent=2))
(args.out/'new-pair-identities.json').write_text(json.dumps(sorted(new_pairs),indent=2))
print(json.dumps(metrics,indent=2))
