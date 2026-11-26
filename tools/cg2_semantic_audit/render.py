import json,pathlib,sys,hashlib,sqlite3,collections,csv
from audit_notes import p1,p4
import argparse
ap=argparse.ArgumentParser();ap.add_argument('--work',type=pathlib.Path,required=True);ap.add_argument('--out',type=pathlib.Path,required=True);args=ap.parse_args()
B=args.work;O=args.out;corpus=sorted(json.load(open(B/'corpus.json')),key=lambda r:r['number']);obs=[r['payload'] for r in json.load(open(B/'cg2_semantic_observations.json'))];rels=sorted([r['payload'] for r in json.load(open(B/'cg2_claim_relations.json'))],key=lambda r:r['observation']['input']['pair']['id']);ids={k['id']:f"{r['number']}.{j}" for r in corpus for j,k in enumerate(r['payload']['claims'],1)};by={f"{r['number']}.{j}":(r,k) for r in corpus for j,k in enumerate(r['payload']['claims'],1)}
def jd(x):return json.dumps(x,ensure_ascii=False,indent=2)
def verdict(o,st):return (o.get(st) or {}).get('judgement',{}).get('verdict',{})
def quote(s):return '\n'.join('> '+x for x in s.splitlines())
(O/'corpus.json').write_text(jd(corpus))
lines=['# Source and extraction audit','All 40 immutable current sources and 111 claims were reviewed. Numbering follows capture/revision insertion order, matching the live report. Source-supported judgments remain provisional pending owner adjudication. Original source is authoritative; metadata can be semantically wrong despite exact quotations.','']
for r in corpus:
 n=r['number'];lines += [f'## {n}. {r["source"]["title"]}',f'Object `{r["object_id"]}` · revision `{r["revision_id"]}` · extractor `{r["extractor"]}`',quote(r['source']['body']),'',p1[n],'']
 for j,k in enumerate(r['payload']['claims'],1):
  lines += [f'### {n}.{j}',k['statement'],'',f'ID `{k["id"]}`. {k["modality"]}; {k["epistemic_status"]}; {k["polarity"]}. Subject: {k["subject"]}. Predicate: {k["predicate"]}. Value: {k["value"]}.', '','```json',jd({x:k[x] for x in ['anchors','context','conditions','quantifiers','scope','time','context_group']}),'```','']
(O/'extraction-review.md').write_text('\n'.join(lines))
lines=['# All 31 P4 cases','Each case includes both complete sources, selected stored claims, all retained native assessment fields and exact evidence spans. These are normalized native records, not preserved verbatim HTTP responses. The invalid-citation raw output is unavailable. Audit conclusions below are source-based provisional judgments.','']
for i,r in enumerate(rels,1):
 o=r['observation'];inp=o['input'];a=ids[inp['pair']['a']];b=ids[inp['pair']['b']];ass=r.get('assessment');cat,why=p4[i]
 lines += [f'## P{i:02d}: {a} ↔ {b}',f'Candidate `{inp["pair"]["id"]}` · relation `{r["id"]}` · run `{r["run"]}`',f'Proposed **{r["kind"]} / {r["direction"]}**. Persisted **{r["status"]} / {r["reason"]}**.','']
 for side in ['a','b']:
  ss=inp[side];lines += [f'### Source {side.upper()}: {ss["snapshot"]["title"]}',f'Revision `{ss["snapshot"]["key"]["revision"]}`',quote(ss['snapshot']['body']),'',f'Selected claim: {ss["claim"]["statement"]}','']
 lines += ['### Decisions','```json',jd({'drex':verdict(o,'one'),'drex_confidence':o['one']['judgement']['confidence'],'muse':verdict(o,'two'),'S2_reading':o['two'].get('reading'),'P4_native_assessment':ass,'proposed_or_final_evidence':r['evidence']}),'```','',f'### Independent cause: {cat}',why,'']
(O/'p4-review.md').write_text('\n'.join(lines));(O/'positive-records.json').write_text(jd(rels))
# All observed pair decisions, normalized without repeated source/projection payloads.
compact=[]
for o in obs:
 compact.append({'candidate_id':o['input']['pair']['id'],'a':ids[o['input']['pair']['a']],'b':ids[o['input']['pair']['b']],'channels':o['input']['channels'],'coverage':o['input']['coverage'],**{k:o[k] for k in ['one','two','effective','route','failure']}})
(O/'selected-decisions.json').write_text(jd(compact))
lines=['# S1/S2 disagreements','All 21 no_relation-to-positive promotions are included. Full original source text and claims are in extraction-review.md; every promoted case has its complete source pair in p4-review.md. Both predictions below are model outputs, not gold labels.','']
for i,r in enumerate(rels,1):
 o=r['observation'];d=verdict(o,'one').get('detail',{})
 if d.get('outcome')!='no_relation':continue
 a=ids[o['input']['pair']['a']];b=ids[o['input']['pair']['b']];lines += [f'## P{i:02d}: {a} ↔ {b}',f'A: {o["input"]["a"]["claim"]["statement"]}',f'B: {o["input"]["b"]["claim"]["statement"]}',f'Drex: `{jd(d)}`; Muse: `{jd(verdict(o,"two"))}`',f'Native: {r["reason"]}. Independent status: **{p4[i][0]}**. {p4[i][1]}','']
lines += ['## Other transitions','']
for o in obs:
 d=verdict(o,'one').get('detail',{});e=verdict(o,'two')
 if d.get('outcome')=='relation':
  a=ids[o['input']['pair']['a']];b=ids[o['input']['pair']['b']];lines += [f'- `{o["input"]["pair"]["id"]}` ({a}, {b}): {json.dumps(d)} → {json.dumps(e)}. Sources: {by[a][0]["source"]["title"]} / {by[b][0]["source"]["title"]}.']
lines += ['','The two S1 positives rejected by S2 both use title-only claim 2.1. One-owner title cannot establish a full ownership-recording process; the duplicates judgment also lacks active-workflow scope. These are not automatically S2 false negatives. Full stored decisions and source references are in selected-decisions.json.','Both effective unresolved cases are retained there: checkpoint vs trace (`0b93e830...`) is held by prerequisite-review policy despite S2 no_relation; index purpose vs multi-file context loss (`203ec1a3...`) abstains with incompatible scope. Neither justifies counting a missing network response.']
(O/'s1-s2-review.md').write_text('\n'.join(lines))
# Keep project-specific plans and request records, never unrelated projects.
c=sqlite3.connect(B/'snapshot.sqlite');c.row_factory=sqlite3.Row;P='6e434e5e-8c40-4d3b-90f3-7661ee12f677';tables={}
for t in ['cg2_semantic_runs','cg2_semantic_requests','cg2_verification_attempts','cg2_evolution_jobs','cg2_evolution_sources']:
 q='select * from '+t+(' where run_id in (select id from cg2_semantic_runs where project_id=?)' if t in ['cg2_semantic_requests','cg2_verification_attempts'] else ' where project_id=?');rr=[dict(x) for x in c.execute(q,(P,))]
 for r in rr:
  for k,v in list(r.items()):
   if isinstance(v,str) and v[:1] in ['{','[']:
    try:r[k]=json.loads(v)
    except ValueError:pass
 tables[t]=rr
tables['cg2_evolution_attempts']=[dict(r) for r in c.execute('select a.* from cg2_evolution_attempts a join cg2_evolution_jobs j on j.id=a.job_id where j.project_id=?',(P,))]
for r in tables['cg2_evolution_attempts']:
 if r.get('diagnostic'):r['diagnostic']=json.loads(r['diagnostic'])
(O/'execution-records.json').write_text(jd(tables))
# Replay details for both directions of important missed source pairs, full ranks kept in local work directory.
re=json.load(open(B/'replay-results.json'));details={}
for mode,rr in re.items():
 details[mode]={}
 for a,b in [(18,19),(33,34),(14,15),(16,17),(21,22),(22,25)]:
  for x,y in [(a,b),(b,a)]:
   r=rr[str(x)];other=next(z for z in corpus if z['number']==y)['object_id'];sel=r['selected']['candidates'];details[mode][f'{x}->{y}']={'final_budget':r['selected']['final_budget'],'candidates':[dict(rank=i+1,**z,selected=z in sel) for i,z in enumerate(r['ranked']) if z['pair']['other']['object']==other]}
(O/'retrieval-cases.json').write_text(jd(details));(O/'replay-summary.json').write_text((B/'replay-summary.json').read_text())
# Exact quote validation all projections and stored relation evidence.
checked=0
for r in corpus:
 for k in r['payload']['claims']:
  spans=k['anchors']+k['context']+[z['source'] for z in k['conditions']]+k['quantifiers']+([k['scope']] if k['scope'] else [])+([k['time']['source']] if k['time'] else [])
  for s in spans:assert r['source'][s['field']].encode()[s['start_utf8']:s['end_utf8']].decode()==s['quote'];checked+=1
valid=0
for r in rels:
 for e in r['evidence']:
  source=by[ids[e['claim']]][0]['source'];s=e['span'];assert source[s['field']].encode()[s['start_utf8']:s['end_utf8']].decode()==s['quote'];valid+=1
print('exact spans',checked,'relation evidence',valid)
