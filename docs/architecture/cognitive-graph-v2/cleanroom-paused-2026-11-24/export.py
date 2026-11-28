import pathlib,sqlite3,json,collections,datetime
root=pathlib.Path.home()/'Library/Application Support/dev.kaloyan.arthur.cg2-cleanroom-20261124'
p='14e5e035-a494-4b1d-ac38-cb749e68cde9'
out=pathlib.Path('/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/docs/architecture/cognitive-graph-v2/cleanroom-paused-2026-11-24/snapshot');out.mkdir(exist_ok=True)
c=sqlite3.connect(f'file:{root}/arthur.db?mode=ro',uri=True);c.row_factory=sqlite3.Row
for table in ['cg2_claim_projections','cg2_semantic_runs','cg2_semantic_requests','cg2_semantic_observations','cg2_verification_attempts','cg2_claim_relations','cg2_relation_history','cg2_evolution_jobs','cg2_evolution_attempts','cg2_discovery_deltas','cg2_evolution_sources']:
 rows=[]
 for r in c.execute('select * from '+table):
  d=dict(r)
  for k,v in d.items():
   if isinstance(v,str) and v[:1] in '{[':
    try:d[k]=json.loads(v)
    except ValueError:pass
  rows.append(d)
 (out/(table+'.json')).write_text(json.dumps(rows,ensure_ascii=False,indent=2))
sources=[dict(r) for r in c.execute('select id,title,body,current_revision_id from knowledge_objects where project_id=?',(p,))]
(out/'sources.json').write_text(json.dumps(sources,ensure_ascii=False,indent=2))
emb=[dict(r) for r in c.execute('select project_id,object_id,claim_id,revision_id,generation,space,input_hash,dimensions,template,failure,length(vector) as vector_bytes from cg2_embeddings where project_id=?',(p,))]
(out/'embeddings.json').write_text(json.dumps(emb,ensure_ascii=False,indent=2))
(out/'audit.json').write_text(json.dumps([json.loads(x) for x in (root/('graph-generation-'+p+'.jsonl')).read_text().splitlines()],ensure_ascii=False,indent=2))
print('snapshot',datetime.datetime.now().isoformat())
