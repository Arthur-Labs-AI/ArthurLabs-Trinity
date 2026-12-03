"""Read-only evidence extraction. Never opens a provider or writes the live DB."""
import argparse, hashlib, json, pathlib, sqlite3
ap=argparse.ArgumentParser();ap.add_argument('--database',type=pathlib.Path,required=True);ap.add_argument('--work',type=pathlib.Path,required=True);args=ap.parse_args()
P='6e434e5e-8c40-4d3b-90f3-7661ee12f677';args.work.mkdir(parents=True,exist_ok=True)
s=sqlite3.connect(args.database.resolve().as_uri()+'?mode=ro',uri=True)
if (args.work/'snapshot.sqlite').exists():raise SystemExit('Refusing to replace existing snapshot; choose a fresh --work directory')
d=sqlite3.connect(args.work/'snapshot.sqlite');s.backup(d);d.close();s.close()
c=sqlite3.connect((args.work/'snapshot.sqlite').resolve().as_uri()+'?mode=ro',uri=True);c.row_factory=sqlite3.Row
for t in ['cg2_claim_projections','cg2_semantic_runs','cg2_semantic_observations','cg2_claim_relations']:
 q='select * from '+t+(' where run_id in (select id from cg2_semantic_runs where project_id=?)' if t=='cg2_semantic_observations' else ' where project_id=?')
 rows=[dict(r) for r in c.execute(q,(P,))]
 for r in rows:
  for k in ['payload','manifest']:
   if k in r:r[k]=json.loads(r[k])
 (args.work/(t+'.json')).write_text(json.dumps(rows,ensure_ascii=False,indent=2))
rows=json.load(open(args.work/'cg2_claim_projections.json'))
rows.sort(key=lambda r:c.execute('select seq from thought_revisions where id=?',(r['revision_id'],)).fetchone()[0])
for i,r in enumerate(rows,1):
 r['number']=i;r['source']=dict(c.execute('select title,body from thought_revisions where id=?',(r['revision_id'],)).fetchone())
(args.work/'corpus.json').write_text(json.dumps(rows,ensure_ascii=False,indent=2))
print(json.dumps({'project':P,'sources':len(rows),'snapshot_sha256':hashlib.sha256((args.work/'snapshot.sqlite').read_bytes()).hexdigest()}))
