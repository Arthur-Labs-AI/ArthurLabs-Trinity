import os,re
td=os.environ['TEMP']
lines=open(os.path.join(td,'lvc125.txt'),encoding='utf-8').read().split('\n')
for pat in ['OE','Ioff','partial','power down','VIH','VIL',' ей','Hi-Z','high-impedance','function table','OUTPUT','absolute maximum','input voltage','output voltage','leakage',' 3-V ','3 V','2.7 V']:
    hits=[n for n,ln in enumerate(lines) if re.search(pat,ln)][:5]
    for n in hits:
        print('[%s:%d] %s' % (pat,n,lines[n].strip()[:190]))
