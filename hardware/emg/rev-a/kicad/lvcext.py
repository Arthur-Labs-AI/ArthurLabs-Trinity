import os
td=os.environ['TEMP']
from pypdf import PdfReader
p=os.path.join(td,'lvc125.pdf')
r=PdfReader(p)
t=''.join([(pg.extract_text() or '') for pg in r.pages])
open(os.path.join(td,'lvc125.txt'),'w',encoding='utf-8').write(t)
print('pages=%d chars=%d' % (len(r.pages),len(t)))
