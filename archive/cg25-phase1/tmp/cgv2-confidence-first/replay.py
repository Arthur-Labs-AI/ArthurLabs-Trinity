import json
from pathlib import Path

root = Path(__file__).parent
def cohort(directory):
    rows = json.loads((directory/'score.json').read_text())['primary']['decisions']
    routes = {r['id']: r for r in json.loads((directory/'routing.json').read_text())['rows']}
    result = {}
    for t in (.60,.70,.75,.80,.85,.90,.95):
        report = {}
        for name in ('old','confidence','choice','margin'):
            def score(row):
                if name == 'choice':
                    key = row['predicted']
                    if row['predicted_direction'] in ('a_to_b','b_to_a'):
                        key += '_'+row['predicted_direction']
                    return (row['probabilities'] or {}).get(key)
                return row['margin' if name == 'margin' else 'confidence']
            def row_weight(row):
                if row['predicted'] in (None,'uncertain') or score(row) is None or score(row) < t:
                    return 0
                if name != 'old':
                    return 1
                route = routes[row['id']]
                if route['route']['reasons'] != ['uncalibrated_confidence']:
                    return 0
                return 1-route['negative_audit_ppm']/1e6 if row['predicted']=='no_relation' else 1
            def summarize(group):
                accepted = [(row, row_weight(row)) for row in group]
                total = sum(weight for row,weight in accepted)
                errors = [(row,weight) for row,weight in accepted if weight and not row['correct']]
                return dict(n=len(group),accepted=total,wrong=sum(w for r,w in errors),
                            positives=sum(w for r,w in accepted if r['predicted']!='no_relation'),
                            negatives=sum(w for r,w in accepted if r['predicted']=='no_relation'),
                            errors=[{k:r[k] for k in ('id','reference','reference_direction','predicted','predicted_direction','confidence','margin')} for r,w in errors])
            report[name]=dict(overall=summarize(rows),
                              language={l:summarize([r for r in rows if r['language']==l]) for l in ('bg','en')},
                              kind={k:summarize([r for r in rows if r['reference']==k]) for k in sorted({r['reference'] for r in rows})})
        result[f'{t:.2f}']=report
    return result

locations = dict(development=root.parent/'cgv2-drex-optimization'/'dev-examples',
                 structured=root.parent/'cgv2-final-qualification'/'live-structured',
                 seed_development=root.parent/'cgv2-final-qualification'/'live-development')
if (root/'live-fresh'/'routing.json').exists():
    locations['fresh']=root/'live-fresh'
print(json.dumps({name:cohort(directory) for name,directory in locations.items()},indent=2))
