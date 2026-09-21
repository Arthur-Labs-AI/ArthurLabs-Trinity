"""Independent copper-extent overlap checker for Pass-1 routes.
Parses working PCB: F.Cu/B.Cu pads (rects), route segments (by net), vias (barrels).
Reports every foreign-copper pair with edge gap < 0.2 (track-pad, track-track, via-pad, via-track, via-via).
Same-net pairs skipped (connections). B.Cu vs F.Cu skipped except via barrels (which span layers).
Usage: python3 recover/geocheck.py -> exit 2 if any overlap (edge < 0.0 i.e. touching), exit 1 if proximities <0.2, exit 0 if clean."""
import re, math, sys
PCP='ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'
s=open(PCP).read()
# pads: (x,y,hw,hh,net,side)
pads=[]
starts=[m.start() for m in re.finditer(r'\(footprint "', s)]
for k,st in enumerate(starts):
    e=starts[k+1] if k+1<len(starts) else len(s)
    blk=s[st:e]
    a=re.search(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)([^)]*)\)', blk[:800])
    cx,cy=float(a.group(1)),float(a.group(2))
    rot=90 if ' 90' in (a.group(3) or '') else 0
    idx=0
    while True:
        j=blk.find('(pad "', idx)
        if j<0: break
        seg=blk[j:j+520].replace(chr(10),' ')
        m2=re.search(r'\(pad\s+"([^"]+)"\s+(\S+)\s+(\S+)\s+\(at\s+(-?[\d.]+)\s+(-?[\d.]+)[^\)]*\)\s+\(size\s+(-?[\d.]+)\s+(-?[\d.]+)[^\)]*\)\s+\(layers\s+"?([^\)"]+)"?', seg)
        if m2:
            ox,oy=float(m2.group(4)),float(m2.group(5))
            if rot==90: ox,oy=oy,-ox
            hw,hh=float(m2.group(6))/2,float(m2.group(7))/2
            if rot==90: hw,hh=hh,hw
            mn=re.search(r'\(net\s+\d+\s+"([^"]*)"\)', seg)
            net=mn.group(1) if mn else ''
            pads.append((round(cx+ox,4),round(cy+oy,4),hw,hh,net,m2.group(8)))
        idx=j+6
# route segments: top-level (segment ...) lines only
segs=[]
for line in s.split('\n'):
    if line.startswith('\t(segment '):
        m=re.search(r'\(start ([\d.\-]+) ([\d.\-]+)\) \(end ([\d.\-]+) ([\d.\-]+)\) \(width ([\d.\-]+)\) \(layer "([^"]+)"\) \(net (\d+)\)', line)
        nm=re.search(r'\(net \d+\)', line)
        # net id -> name via header
        segs.append((float(m.group(1)),float(m.group(2)),float(m.group(3)),float(m.group(4)),float(m.group(5))/2,m.group(6),int(m.group(7))))
# net id -> name
netnames=dict((int(i),n) for i,n in re.findall(r'\(net\s+(\d+)\s+"([^"]*)"\)', s))
# vias: top-level (via ...) lines
vias=[]
for line in s.split('\n'):
    if line.startswith('\t(via '):
        m=re.search(r'\(at ([\d.\-]+) ([\d.\-]+)\) \(size ([\d.\-]+)\) \(drill ([\d.\-]+)\).*\(net (\d+)\)', line)
        vias.append((float(m.group(1)),float(m.group(2)),float(m.group(3))/2,int(m.group(5))))
print(f'pads={len(pads)} segs={len(segs)} vias={len(vias)}')

def seg_seg(ax,ay,bx,by,cx,cy,dx,dy):
    # min centerline distance between segments
    def pt_seg(px,py,ax,ay,bx,by):
        vx,vy=bx-ax,by-ay
        L2=vx*vx+vy*vy
        if L2==0: return math.hypot(px-ax,py-ay)
        t=max(0,min(1,((px-ax)*vx+(py-ay)*vy)/L2))
        return math.hypot(px-(ax+t*vx),py-(ay+t*vy))
    return min(pt_seg(ax,ay,cx,cy,dx,dy),pt_seg(bx,by,cx,cy,dx,dy),pt_seg(cx,cy,ax,ay,bx,by),pt_seg(dx,dy,ax,ay,bx,by))

def seg_rect(ax,ay,bx,by,rx,ry,hw,hh):
    # min centerline-to-rect distance (0 if crossing/inside)
    # sample + edge crossings
    if min(ax,bx)<=rx+hw and max(ax,bx)>=rx-hw and min(ay,by)<=ry+hh and max(ay,by)>=ry-hh:
        # bbox overlap: check precisely via sampling
        pass
    best=1e9
    N=40
    for i in range(N+1):
        t=i/N; px=ax+t*(bx-ax); py=ay+t*(by-ay)
        best=min(best, math.hypot(max(abs(px-rx)-hw,0), max(abs(py-ry)-hh,0)))
    return best

issues=[]
# track vs pad (same layer only; F.Cu track vs B.Cu pad skipped and vice versa)
for (ax,ay,bx,by,hw,layer,nid) in segs:
    nname=netnames.get(nid,'?')
    for (rx,ry,phw,phh,pnet,play) in pads:
        if pnet==nname: continue
        if ('F.Cu' in layer) != ('F.Cu' in play):
            # different sides: only matters if copper overlaps in projection? No (different layers, no contact). Skip.
            continue
        if 'In2' in layer: continue  # L3 vs pads: no contact
        d=seg_rect(ax,ay,bx,by,rx,ry,phw,phh)-hw
        if d<0.2:
            issues.append(('track-pad',round(d,4),nname,layer,f"({ax},{ay})->({bx},{by})",pnet,f"pad@({rx},{ry})"))
# track vs track same layer, different nets
L=len(segs)
for i in range(L):
    ax,ay,bx,by,hw,layer,nid=segs[i]
    for j in range(i+1,L):
        cx,cy,dx,dy,hw2,layer2,nid2=segs[j]
        if layer!=layer2 or nid==nid2: continue
        d=seg_seg(ax,ay,bx,by,cx,cy,dx,dy)-hw-hw2
        if d<0.2:
            issues.append(('track-track',round(d,4),netnames.get(nid),layer,f"({ax},{ay})->({bx},{by})",netnames.get(nid2),f"({cx},{cy})->({dx},{dy})"))
# via vs pad (barrel spans layers: check ALL pads regardless of side)
for (vx,vy,vr,nid) in vias:
    nname=netnames.get(nid,'?')
    for (rx,ry,phw,phh,pnet,play) in pads:
        if pnet==nname: continue
        d=math.hypot(max(abs(vx-rx)-phw,0),max(abs(vy-ry)-phh,0))-vr
        if d<0.2:
            issues.append(('via-pad',round(d,4),nname,f"via@({vx},{vy})",pnet,f"pad@({rx},{ry})"))
# via vs track (track on any copper layer; barrel spans all)
for (vx,vy,vr,nid) in vias:
    nname=netnames.get(nid,'?')
    for (ax,ay,bx,by,hw,layer,nid2) in segs:
        if nid==nid2: continue
        # point-seg centerline minus both extents
        vx1,vy1=bx-ax,by-ay
        L2=vx1*vx1+vy1*vy1
        if L2==0: dd=math.hypot(vx-ax,vy-ay)
        else:
            t=max(0,min(1,((vx-ax)*vx1+(vy-ay)*vy1)/L2))
            dd=math.hypot(vx-(ax+t*vx1),vy-(ay+t*vy1))
        if dd-vr-hw<0.2:
            issues.append(('via-track',round(dd-vr-hw,4),nname,f"via@({vx},{vy})",netnames.get(nid2),f"({ax},{ay})->({bx},{by})"))
# via vs via
for i in range(len(vias)):
    for j in range(i+1,len(vias)):
        if vias[i][3]==vias[j][3]: continue
        d=math.hypot(vias[i][0]-vias[j][0],vias[i][1]-vias[j][1])-vias[i][2]-vias[j][2]
        if d<0.2:
            issues.append(('via-via',round(d,4),netnames.get(vias[i][3]),f"via@({vias[i][0]},{vias[i][1]})",netnames.get(vias[j][3]),f"via@({vias[j][0]},{vias[j][1]})"))
print('foreign pairs with edge gap < 0.2:', len(issues))
ov=sorted([x for x in issues if x[1]<=0.0], key=lambda x:x[1])
px=sorted([x for x in issues if 0.0<x[1]<0.2], key=lambda x:x[1])
print('OVERLAPS (<=0):', len(ov))
for x in ov[:30]: print('  ',x)
print('PROXIMITIES (0-0.2):', len(px))
for x in px[:40]: print('  ',x)
open('/tmp/geocheck.json','w').write(__import__('json').dumps({'overlaps':ov,'prox':px},indent=1))
sys_exit=2 if ov else (1 if px else 0)
import sys as _s; _s.exit(sys_exit)
