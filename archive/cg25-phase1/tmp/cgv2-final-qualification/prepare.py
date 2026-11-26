import copy,csv,json
from pathlib import Path
d=Path('docs/architecture/cognitive-graph-v2')
root=Path(__file__).parent
prior=d/'quality/drex-phase2a.tsv'
header=next(csv.reader(prior.open(), delimiter='\t'))

def span(body, quote):
    start=len(body[:body.index(quote)].encode())
    return dict(field='body', start_utf8=start, end_utf8=start+len(quote.encode()), quote=quote)

def side(snapshot, extraction, claim):
    return dict(snapshot=snapshot, extraction=extraction, claim=claim, generation=0, publication='')

def pair(id,a,b):
    return dict(pair=dict(id=id,a=a['claim']['id'],b=b['claim']['id'],a_revision=a['snapshot']['key']['revision'],b_revision=b['snapshot']['key']['revision']),
                a=a,b=b,channels={'exhaustive':1},coverage=dict(partial_budget=False,partial_claims=False,missing_vectors=0,graph_truncated=False,object_only_pairs=0),
                ontology_version='cg2.ontology.1',pipeline_version='cg2.classification.1',policy_version='cg2.drex-development.1',project_epoch='cg2.drex-development.1')

def write(name,rows,inputs):
    assert len(rows)==len(inputs)
    with (root/(name+'.tsv')).open('w',newline='') as f:
        wr=csv.DictWriter(f,header,delimiter='\t',lineterminator='\n');wr.writeheader();wr.writerows(rows)
    (root/(name+'-inputs.json')).write_text(json.dumps(inputs,ensure_ascii=False,indent=2)+'\n')

def seeds(group):
    raw=json.loads((d/f'seed-{group}.json').read_bytes())
    rows=[]; inputs={}
    for project in raw['projects']:
        for step in project['checkpoints']:
            claims={}
            for obj in step['objects']:
                for c in obj['extraction']['claims']:
                    claims[c['id']]=side(obj['snapshot'],obj['extraction'],c)
            for info in step['pairs']:
                if info['language'] not in ('bg','en'):continue
                id=info['pair']['id'].replace('/','-')
                a,b=(claims[info['pair'][side]] for side in ('a','b'))
                inputs[id]=pair(id,a,b)
                g=info['gold']
                rows.append(dict(id=id,family=project['id'],language=info['language'],kind=g.get('kind','no_relation'),direction=g.get('direction','-'),challenge='native_seed',a_slot='0',b_slot='0',a=a['snapshot']['body'].replace('\n',' ¶ '),b=b['snapshot']['body'].replace('\n',' ¶ '),rationale=info['rationale'],provenance='native_seed_reference',review_note='Existing frozen native fixture.'))
    write(group,rows,inputs)

subjects=[
 'rental helmets','observatory admission','талон','връщане на книги',
 'exercise T6 safety log','damaged crates','ниво на река','отчет за старт Н4',
 'consignment inspection sheet','thermal probe and test','валидност на талон','проверка на документа',
 'October badge rule','batch H cracked tiles','нощен индикатор','тегло на сандъка',
 'lift cable','van arrival log','речно русло','неизправни датчици',
 'enrollment filing','delivery gate','начин на плащане','работно време на приема',
 'cold-room card reader','gutter mount','резервен мост','четливост на маркер',
 'lift operation','shutter position','червен бутон','рафтове в склад',
]
# Attach exact qualifier spans to the original sentences. Blank sides retain the original full assertion.
qual={
 2:[('exception','except school groups'),('only_when','On Mondays')],
 5:[('scope','for exercise T6'),('scope','for exercise T6')],
 8:[('scope','В отчета за старт Н4'),('scope','В отчета за старт Н4')],
 9:[('unless','lacking a signed inspection sheet'),None],
 10:[None,('only_when','only while the thermal probe stays seated in the valve body')],
 11:[None,('unless','без талон, разпознат от четеца като валиден')],
 12:[('only_when','единствено след проверка на номера му'),None],
 13:[('time','During the October session'),('time','During that same October session')],
 14:[('scope','at inspection'),('scope','The inspection of batch H')],
 15:[('if','При работа в нощен режим'),('if','При работа в същия нощен режим')],
 16:[('time','В 10 часа'),('time','В 10 часа')],
 17:[('context','Seeing that test M showed the lift cable stretched by 9 mm'),None],
 18:[None,('context','From those late arrivals on the arrival sheet')],
 19:[None,('context','Въз основа на това изместване от пробата')],
 20:[('context','От показанието за два неизправни датчика'),None],
 21:[None,('scope','Under the retired enrollment rule')],
 22:[None,('if','When the upper gate repairs are complete')],
 23:[('time','От август'),None],
 24:[('scope','При стария график'),('time','От първия работен ден на юли')],
 25:[('scope','In seven cold-room trials'),('scope','under the cold-room trial conditions')],
 26:[('scope','under the test setup'),('scope','In five simulated heavy-rain trials under that setup')],
 27:[('if','при затворено основно трасе'),('scope','В три пробни затваряния на основното трасе')],
 28:[('scope','При пет проверки във влажна среда'),('scope','при проверените влажни условия')],
 29:[('context',"The meeting notes record a visitor's unconfirmed rumor"),('time','throughout that day')],
 30:[('time','The overnight crew'),('time','During the afternoon tour')],
 31:[('scope','но системата може да го подаде и автоматично'),None],
}
deontic={9:('prohibition','assertion'),10:('assertion','requirement'),11:('assertion','prohibition'),12:('requirement','assertion'),13:('requirement','prohibition'),21:('requirement','requirement'),22:('requirement','requirement'),23:('requirement','requirement')}
neg={(2,0),(4,0),(9,0),(11,1),(13,1),(14,0),(15,1)}
def fresh():
    rows=list(csv.DictReader((d/'quality/drex-optimization-validation.tsv').open(),delimiter='\t'))
    inputs={}
    for i,r in enumerate(rows,1):
        sides=[]
        for j,column in enumerate(('a','b')):
            body=r[column]
            subject=subjects[i-1] if i!=32 else ('склад за инструменти','склад за документи')[j]
            key={'project':r['id'],'object':r['id']+'-'+column,'revision':r['id']+'-'+column+'-r1'}
            s=dict(key=key,title=subject,body=body)
            c=dict(id=key['object']+'-claim',statement=body,subject=subject,predicate=body,value=None,
                modality=deontic.get(i,('fact','fact'))[j],polarity='negative' if (i,j) in neg else 'positive',
                epistemic_status='reported' if (i,j)==(29,0) else 'asserted',
                anchors=[span(body,body)],context=[],context_group=None,conditions=[],quantifiers=[],scope=None,time=None)
            if q:=qual.get(i,(None,None))[j]:
                kind,quote=q
                anchor=span(body,quote)
                if kind in {'if','unless','only_when','exception'}: c['conditions']=[dict(kind=kind,source=anchor)]
                if kind=='time': c['time']=dict(source=anchor,status='unspecified')
                if kind=='scope': c['scope']=anchor
                if kind=='context':
                    c['context']=[anchor]
                    # Preserve source context separately from the claim assertion.
                    offset=body.index(quote)+len(quote)
                    focal=body[offset:].lstrip(' ,')
                    c['statement']=focal
                    c['predicate']=focal
                    c['anchors']=[span(body,focal)]
            extraction=dict(version='cg2.claims.1',key=key,status='complete',claims=[c])
            sides.append(side(s,extraction,c))
        inputs[r['id']]=pair(r['id'],*sides)
        r['review_note']='Frozen original label, authored P1-format projection with exact source qualifiers.'
    write('structured',rows,inputs)
    selected={2,5,9,15,19,22,28,29}
    swapped=[]; projected={}
    for i,row in enumerate(rows,1):
        if i not in selected: continue
        s=copy.deepcopy(row); s['id']+='-swap'
        s['a'],s['b']=s['b'],s['a']
        s['direction']={'a_to_b':'b_to_a','b_to_a':'a_to_b'}.get(s['direction'],s['direction'])
        inp=inputs[row['id']]
        projected[s['id']]=pair(s['id'],inp['b'],inp['a'])
        swapped.append(s)
    write('swaps',swapped,projected)

seeds('train')
seeds('development')
fresh()
