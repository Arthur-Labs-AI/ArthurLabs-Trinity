import re, math
from collections import defaultdict, namedtuple
s=open('ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb').read()
netnames=dict((int(i),n) for i,n in re.findall(r'\(net\s+(\d+)\s+"([^"]*)"\)', s))
Pad=namedtuple('Pad',['ref','pn','x','y','hw','hh'])
starts=[m.start() for m in re.finditer(r'\(footprint "', s)]
pads=defaultdict(list)
for k,st in enumerate(starts):
    e=starts[k+1] if k+1<len(starts) else len(s)
    blk=s[st:e]
    ref=re.search(r'\(property "Reference" "([^"]+)"', blk).group(1)
    a=re.search(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)([^)]*)\)', blk[:800])
    cx,cy=float(a.group(1)),float(a.group(2))
    rot=90 if ' 90' in a.group(3) else 0
    idx=0
    while True:
        j=blk.find('(pad "', idx)
        if j<0: break
        seg=blk[j:j+500].replace(chr(10),' ')
        m2=re.search(r'\(pad\s+"([^"]+)"', seg)
        at=re.search(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)', seg)
        sz=re.search(r'\(size\s+(-?[\d.]+)\s+(-?[\d.]+)', seg)
        nt=re.search(r'\(net\s+(\d+)\s+"([^"]*)"\)', seg)
        if m2 and at and sz and nt:
            ox,oy=float(at.group(1)),float(at.group(2))
            if rot==90: ox,oy=oy,-ox
            hw,hh=float(sz.group(1))/2,float(sz.group(2))/2
            if rot==90: hw,hh=hh,hw
            pads[nt.group(2)].append(Pad(ref,m2.group(1),round(cx+ox,3),round(cy+oy,3),hw,hh))
        idx=j+6
segs=defaultdict(list); vias=defaultdict(list)
for line in s.split(chr(10)):
    if line.startswith(chr(9)+'(segment '):
        m=re.search(r'\(start ([\d.\-]+) ([\d.\-]+)\) \(end ([\d.\-]+) ([\d.\-]+)\).*\(layer "([^"]+)"\) \(net (\d+)\)', line)
        segs[netnames[int(m.group(6))]].append(((float(m.group(1)),float(m.group(2))),(float(m.group(3)),float(m.group(4)))))
    elif line.startswith(chr(9)+'(via '):
        m=re.search(r'\(at ([\d.\-]+) ([\d.\-]+)\).*\(net (\d+)\)', line)
        vias[netnames[int(m.group(3))]].append((float(m.group(1)),float(m.group(2))))
for net in ['VREFP_2V4','VCAP1','VCAP2','VCAP3','VCAP4','VCM','RLDINV','RLDOUT']:
    items=[]
    for p in pads[net]: items.append(('pad',p))
    for (a,b) in segs[net]:
        ia=len(items); items.append(('ep',a[0],a[1])); ib=len(items); items.append(('ep',b[0],b[1]))
        items.append(('link',ia,ib))
    for (vx,vy) in vias[net]: items.append(('via',vx,vy))
    parent=list(range(len(items)))
    def find(x):
        while parent[x]!=x:
            parent[x]=parent[parent[x]]; x=parent[x]
        return x
    N=len(items)
    for i in range(N):
        for j in range(i+1,N):
            A,B=items[i],items[j]
            link=False
            if A[0]=='link' or B[0]=='link': continue
            if A[0]=='pad' and B[0]=='ep':
                p=A[1]
                if abs(B[1]-p.x)<=p.hw+0.15 and abs(B[2]-p.y)<=p.hh+0.15: link=True
            elif A[0]=='ep' and B[0]=='pad':
                p=B[1]
                if abs(A[1]-p.x)<=p.hw+0.15 and abs(A[2]-p.y)<=p.hh+0.15: link=True
            elif A[0]=='ep' and B[0]=='ep':
                if math.hypot(A[1]-B[1],A[2]-B[2])<0.02: link=True
            elif A[0]=='via' or B[0]=='via':
                Vv,O=(A,B) if A[0]=='via' else (B,A)
                if O[0]=='ep':
                    if math.hypot(Vv[1]-O[1],Vv[2]-O[2])<0.55: link=True
                elif O[0]=='pad':
                    p=O[1]
                    if abs(Vv[1]-p.x)<=p.hw+0.45 and abs(Vv[2]-p.y)<=p.hh+0.45: link=True
                elif O[0]=='via':
                    if math.hypot(Vv[1]-O[1],Vv[2]-O[2])<0.85: link=True
            if link:
                ra,rb=find(i),find(j)
                if ra!=rb: parent[ra]=rb
    for it in items:
        if it[0]=='link':
            ra,rb=find(it[1]),find(it[2])
            if ra!=rb: parent[ra]=rb
    roots={}
    for i,p in enumerate(items):
        if p[0]=='pad': roots.setdefault(find(i),[]).append(p[1].ref+':'+p[1].pn)
    print(net,'pad-groups:',len(roots),sorted([sorted(v) for v in roots.values()]))
