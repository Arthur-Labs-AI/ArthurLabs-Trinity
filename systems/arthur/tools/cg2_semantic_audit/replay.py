import json,sqlite3,struct,subprocess,pathlib,collections
import argparse
ap=argparse.ArgumentParser();ap.add_argument('--work',type=pathlib.Path,required=True);ap.add_argument('--binary',type=pathlib.Path,required=True);ap.add_argument('--legacy',action='store_true');args=ap.parse_args()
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
results={}; summary=[]
for mode in ['historical_reconstruction','current']:
 results[mode]={}
 for r in corpus:
  focus=r['object_id']; historical=mode=='historical_reconstruction' and r['number']!=33
  dd=[d for d in docs if not (historical and num[d['endpoint']['object']]==33 and d['endpoint']['claim'])]
  if historical:dd=[dict(d,vector=None) if num[d['endpoint']['object']]==33 else d for d in dd]
  dd=sorted(dd,key=lambda d:(bool(d['endpoint']['claim']),d['endpoint']['object']!=focus,d['endpoint']['object'],next((j for j,k in enumerate(next(r for r in corpus if r['object_id']==d['endpoint']['object'])['payload']['claims']) if k['id']==d['endpoint']['claim']),0)))
  value=json.loads(subprocess.check_output([str(args.binary)],input=json.dumps(dict(docs=dd,focus=focus,partial=historical,legacy=args.legacy)).encode()))
  results[mode][str(r['number'])]=value
  selected=value['selected']['candidates'];got={tuple(sorted([x['pair']['focus']['claim'],x['pair']['other']['claim']])) for x in selected if x['pair']['focus']['claim']}
  orig={tuple(sorted([o['input']['pair']['a'],o['input']['pair']['b']])) for o in obs if o['input']['a']['snapshot']['key']['object']==focus}
  summary.append(dict(mode=mode,idea=r['number'],selected=len(selected),claim_selected=len(got),object_selected=len(selected)-len(got),ranked=value['selected']['ranked_pairs'],budget=value['selected']['final_budget'],owned_observations=len(orig),owned_not_in_replay=len(orig-got)))
(B/'replay-results.json').write_text(json.dumps(results,ensure_ascii=False));(B/'replay-summary.json').write_text(json.dumps(summary,indent=2))
for mode in results:
 ss=[s for s in summary if s['mode']==mode];pairs={tuple(sorted([x['pair']['focus']['claim'],x['pair']['other']['claim']])) for r in results[mode].values() for x in r['selected']['candidates'] if x['pair']['focus']['claim']}
 print(mode,'selected',sum(x['selected'] for x in ss),'claim instances',sum(x['claim_selected'] for x in ss),'objects',sum(x['object_selected'] for x in ss),'unique claim pairs',len(pairs),'owned absent',sum(x['owned_not_in_replay'] for x in ss))
 print('diffs',[s for s in ss if s['owned_not_in_replay']])
