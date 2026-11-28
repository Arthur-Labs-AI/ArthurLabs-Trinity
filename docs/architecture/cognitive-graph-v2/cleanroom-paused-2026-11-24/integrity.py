import json,pathlib,collections
p=pathlib.Path('/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/docs/architecture/cognitive-graph-v2/cleanroom-paused-2026-11-24/snapshot');read=lambda f:json.loads((p/f).read_text());ss={x['id']:x for x in read('sources.json')};pro=read('cg2_claim_projections.json');claims={z['id']:(ss[x['object_id']],z) for x in pro for z in x['payload']['claims']};rels=[x['payload'] for x in read('cg2_claim_relations.json')];checks=[];errors=[]
for x in rels:
 for side in ['a','b']:
  z=x['observation']['input'][side];s=ss[z['snapshot']['key']['object']]
  if z['snapshot']['key']['revision']!=s['current_revision_id']:errors.append([x['id'],'revision'])
  if z['snapshot']['key']['project']!='14e5e035-a494-4b1d-ac38-cb749e68cde9':errors.append([x['id'],'project'])
 for e in x['evidence']:
  src,_=claims[e['claim']];span=e['span'];text=src[span['field']].encode();ok=text[span['start_utf8']:span['end_utf8']].decode()==span['quote'];checks.append(ok)
  if not ok:errors.append([x['id'],'quote'])
keys=[tuple(sorted([x['observation']['input']['pair']['a'],x['observation']['input']['pair']['b']])) for x in rels]
r={'relations':len(rels),'unique_claim_pairs':len(set(keys)),'evidence_spans':len(checks),'exact_evidence_spans':sum(checks),'errors':errors,'all_current_policy':all(x['policy']=='cg2.evidence.11.muse-diagnostic.1' for x in rels),'trusted_verified':sum(x['status']=='verified' for x in rels)}
(p/'integrity.json').write_text(json.dumps(r,indent=2));print(json.dumps(r))
