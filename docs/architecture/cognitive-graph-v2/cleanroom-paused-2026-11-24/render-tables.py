import json,pathlib
p=pathlib.Path('/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/docs/architecture/cognitive-graph-v2/cleanroom-paused-2026-11-24/snapshot');get=lambda f:json.loads((p/f).read_text())
def decision(v):
 if not v:return 'unfinished'
 d=v.get('detail',{});return d.get('kind') or d.get('outcome') or v['state']
def desc(x):
 if not x['selected']:return 'not selected / extraction unavailable'
 if not x['decision_completed']:return 'selected; no completed decision'
 if not x['status']:return decision(x['effective'])
 return f"{x['kind']}: {x['status']} / {x['reason']}"
lines=['| Case | Original assertions | S1 → S2 | Fresh native disposition |','|---|---|---|---|']
for r in get('reference-evaluation.json'):
 pairs=r['pairs'];classifications='; '.join(f"{decision(x['s1'])} → {decision(x['s2'])}" for x in pairs if x['selected']) or 'not reached'
 outcomes='; '.join(desc(x) for x in pairs) or 'extraction unavailable'
 lines.append(f"| {r['id']} | {r['original_a']} → {r['original_b']} ({r['expected_kind']}) | {classifications} | {outcomes} |")
(p/'REFERENCE-TABLE.md').write_text('\n'.join(lines)+'\n')
lines=['| Prior case | Previous independent assessment | Fresh dispositions |','|---|---|---|']
for r in get('prior-grounded-case-evaluation.json'):
 lines.append(f"| {r['case']} | {r['original_source_review']} | "+('; '.join(desc(x) for x in r['pairs']) or 'no fresh projection; cannot claim policy prevention')+' |')
(p/'PRIOR-CASES.md').write_text('\n'.join(lines)+'\n')
