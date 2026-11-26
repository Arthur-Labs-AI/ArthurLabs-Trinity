exec(open('/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/docs/architecture/cognitive-graph-v2/cleanroom-paused-2026-11-24/pulse.py').read().split('print(')[0]);known=json.load(open('/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/docs/architecture/cognitive-graph-v2/cleanroom-paused-2026-11-24/independent-reviews.json'))
for x in rels:
 if x['reason']=='grounded' and x['id'] not in known:
  print(x['id'],x['kind'],x['direction'])
  for k in ['a','b']:
   z=x['observation']['input'][k];print(k,z['snapshot']['title'],z['snapshot']['body'],'SELECTED',z['claim']['statement'])
