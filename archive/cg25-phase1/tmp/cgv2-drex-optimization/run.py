import hashlib, json, os, pathlib, sqlite3, stat, subprocess, sys
root=pathlib.Path(__file__).parent
workspace=pathlib.Path.cwd()
default=workspace/'docs/architecture/cognitive-graph-v2/quality/drex-phase2a.tsv'
ledger=(pathlib.Path.home()/'Library/Application Support/Arthur CG2 P6-A/standing-v1/spend.sqlite').as_uri()
credential=pathlib.Path('/Users/kaloyannikolov/Projects/A.R.T.H.U.R/.env')
with os.fdopen(os.open(credential,os.O_RDONLY|os.O_NOFOLLOW),encoding='utf-8') as stream:
 meta=os.fstat(stream.fileno())
 assert stat.S_ISREG(meta.st_mode) and meta.st_uid==os.getuid() and not meta.st_mode&0o077 and meta.st_size<=256*1024
 keys=[value.strip().strip('"').strip("'") for line in stream
       for name,_,value in [line.strip().removeprefix('export ').partition('=')]
       if name.strip()=='DREX_API_KEY']
assert len(keys)==1 and keys[0]
command=['cargo','test','--offline','--locked','--manifest-path','apps/arthur/src-tauri/Cargo.toml','--lib','drex_phase2a_entrypoint','--','--ignored']
for spec in sys.argv[1:]:
 name,profile,*source=spec.split(':',2)
 corpus=pathlib.Path(source[0]) if source else default
 out=root/name
 out.mkdir(mode=0o700)
 env=os.environ.copy()
 env.pop('ARTHUR_DREX_PHASE2A_MIXED',None)
 env.pop('DREX_API_KEY',None)
 env.update(ARTHUR_DREX_EXPERIMENT=profile,ARTHUR_DREX_EXPERIMENT_CORPUS=str(corpus),ARTHUR_DREX_PHASE2A_MODE='plan',ARTHUR_DREX_PHASE2A_PLAN=str(out/'plan.json'))
 with (out/'prepare.log').open('x') as log:
  subprocess.run(command,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
 frozen=json.loads((out/'plan.json').read_bytes())
 plan=frozen['plan']
 assert plan['endpoint']=='https://console.nace.ai/v1/systemone'
 assert plan['descriptor']['model']==plan['descriptor']['revision']=='drex-max-v1.1'
 assert plan['descriptor']['input_microusd_per_million']==30000 and plan['descriptor']['output_microusd_per_million']==0
 assert plan['corpus_sha256']==hashlib.sha256(corpus.read_bytes()).hexdigest()
 assert plan['max_microusd']==7865*len(plan['requests'])
 with sqlite3.connect(ledger+'?mode=ro',uri=True) as db:
  assert db.execute('PRAGMA integrity_check').fetchone()==('ok',)
  limit,=db.execute('SELECT ceiling FROM authorization').fetchone()
  used,pending=db.execute('SELECT coalesce(sum(coalesce(charged,reserved)),0), count(*) FILTER (WHERE charged IS NULL) FROM attempts').fetchone()
 assert limit==5000000 and pending==0 and 0<plan['max_microusd']<=min(1000000,limit-used)
 (out/'reference.tsv').write_bytes(corpus.read_bytes())
 print(name,'dispatch',len(plan['requests']),plan['max_microusd'],flush=True)
 env.update(DREX_API_KEY=keys[0],ARTHUR_DREX_PHASE2A_MODE='run',ARTHUR_DREX_PHASE2A_APPROVED_DIGEST=frozen['approval_digest'],ARTHUR_DREX_PHASE2A_OUTPUT=str(out/'run'))
 with (out/'execute.log').open('x') as log:
  subprocess.run(command,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
 env.pop('DREX_API_KEY')
 with (out/'score.json').open('x') as stream:
  subprocess.run(['python3','-B','tools/drex_phase2a.py','--corpus',str(corpus),'--predictions',str(out/'run/predictions.jsonl')], stdout=stream,check=True)
 report=json.loads((out/'score.json').read_bytes())
 print(name,report['primary']['joint_accuracy'],report['usage'],flush=True)
 assert report['primary']['scored']==plan['max_requests']
