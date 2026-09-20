import os,io
td=os.environ['TEMP']
lines=open(os.path.join(td,'lvc125.txt'),encoding='utf-8').read().split('\n')
out=io.open(os.path.join(td,'lvc_all.txt'),'w',encoding='utf-8')
for n,l in enumerate(lines):
    if l.strip(): out.write('%d: %s\n' % (n,l.strip()[:170]))
out.close()
print('wrote')
