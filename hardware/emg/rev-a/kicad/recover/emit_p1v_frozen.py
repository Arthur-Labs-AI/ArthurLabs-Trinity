import re, hashlib
PCP = 'ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'
s = open(PCP).read()
s = '\n'.join(l for l in s.split('\n') if not (l.startswith('\t(segment ') or l.startswith('\t(via ')))

def ts(*parts):
    h = hashlib.md5(('|'.join('%.4f'%p if isinstance(p,float) else str(p) for p in parts)).encode()).hexdigest()
    return 'p1v-'+h[:8]+'-'+h[8:12]+'-4'+h[13:16]+'-8'+h[16:19]+'-'+h[19:31]
NETS = {'VREFP_2V4':55,'VCAP1':50,'VCAP2':51,'VCAP3':52,'VCAP4':53,'VCM':54,'RLDINV':38,'RLDOUT':39,'GND':26}
W = 0.3
segs = []
viapts = []
def route(net, layer, pts, w=W):
    assert len(pts) >= 2, net
    segs.append((net, layer, pts, w))
def via(net, x, y):
    viapts.append((net, x, y))

# VREFP (3 vias)
route('VREFP_2V4','F.Cu',[(14.25,23.9),(13.5,24.5),(12.0,25.0)])
via('VREFP_2V4',12.0,25.0)
route('VREFP_2V4','In2.Cu',[(12.0,25.0),(7.6,16.6)])
via('VREFP_2V4',7.6,16.6)
route('VREFP_2V4','F.Cu',[(7.6,16.6),(5.2,16.6),(5.2,19.5)])
via('VREFP_2V4',5.2,19.5)
route('VREFP_2V4','B.Cu',[(5.2,19.5),(5.2,20.3),(1.725,20.3)])
route('VREFP_2V4','B.Cu',[(5.05,20.3),(5.05,19.725)])
route('VREFP_2V4','B.Cu',[(1.725,20.3),(1.725,19.475)])
# GND companion (2 vias)
route('GND','F.Cu',[(14.75,22.4),(15.55,22.0),(15.55,17.6)])
via('GND',15.55,17.6)
route('GND','In2.Cu',[(15.55,17.6),(15.55,6.0),(6.0,6.0)])
via('GND',6.0,6.0)
route('GND','B.Cu',[(6.0,6.0),(6.0,17.9),(3.275,17.9)])
route('GND','B.Cu',[(6.95,17.9),(6.95,18.275)])
route('GND','B.Cu',[(3.275,17.9),(3.275,18.525)])
# VCAP1 (2 vias)
route('VCAP1','F.Cu',[(16.25,22.4),(16.25,22.1),(16.0,20.3),(15.8,20.3)])
via('VCAP1',15.8,20.3)
route('VCAP1','In2.Cu',[(15.8,20.3),(15.8,25.9),(12.3,25.9)])
via('VCAP1',12.3,25.9)
route('VCAP1','F.Cu',[(12.3,25.9),(14.0,26.3),(14.55,25.725)])
# VCAP1 GND (2 vias)
route('GND','F.Cu',[(17.75,22.4),(18.1,22.6)])
via('GND',18.1,22.6)
route('GND','In2.Cu',[(18.1,22.6),(17.0,25.5)])
via('GND',17.0,25.5)
route('GND','F.Cu',[(17.0,25.5),(16.45,25.5)])
# VCAP2 (2 vias)
route('VCAP2','F.Cu',[(17.25,22.4),(17.25,22.0),(19.4,22.0)])
via('VCAP2',19.4,22.0)
route('VCAP2','In2.Cu',[(19.4,22.0),(19.7,26.1)])
via('VCAP2',19.7,26.1)
route('VCAP2','F.Cu',[(19.7,26.1),(19.325,26.1)])
# VCAP2 GND (0 vias)
route('GND','F.Cu',[(18.1,23.3),(18.5,23.9),(18.5,24.6),(17.875,24.6),(17.875,24.05)])
# VCAP3 (2 vias, corridor y=14.0)
route('VCAP3','F.Cu',[(15.25,11.05),(15.25,14.0),(11.0,14.0)])
via('VCAP3',11.0,14.0)
route('VCAP3','In2.Cu',[(11.0,14.0),(10.5,9.3)])
via('VCAP3',10.5,9.3)
route('VCAP3','F.Cu',[(10.5,9.3),(10.75,8.5)])
# VCAP4 (2 vias)
route('VCAP4','F.Cu',[(15.25,22.4),(15.25,21.5),(14.7,21.5),(14.7,18.2)])
via('VCAP4',14.7,18.2)
route('VCAP4','In2.Cu',[(14.7,18.2),(11.4,6.9)])
via('VCAP4',11.4,6.9)
route('VCAP4','F.Cu',[(11.4,6.9),(11.4,7.2),(12.7,7.2),(12.7,6.0),(13.75,6.0)])
# VCM tie (y=13.0) + stubs
route('VCM','F.Cu',[(11.75,13.0),(12.75,13.0)])
route('VCM','F.Cu',[(11.75,13.0),(11.75,11.1)])
route('VCM','F.Cu',[(12.75,13.0),(12.75,11.1)])
# RLDINV
route('RLDINV','F.Cu',[(12.25,11.1),(12.25,10.7),(13.0,10.7),(14.0,10.0),(14.325,9.0)])
# RLDOUT
route('RLDOUT','F.Cu',[(11.25,11.1),(11.25,10.0),(12.275,9.5)])
route('RLDOUT','F.Cu',[(11.8,9.5),(11.8,10.5),(9.0,10.5),(9.0,6.0),(9.75,6.0)])

out = []
for (net, layer, pts, w) in segs:
    for a, b in zip(pts, pts[1:]):
        out.append('\t(segment (start %.4f %.4f) (end %.4f %.4f) (width %.2f) (layer "%s") (net %d) (tstamp %s))' % (a[0],a[1],b[0],b[1],w,layer,NETS[net],ts('seg',net,layer,a[0],a[1],b[0],b[1])))
for (net, x, y) in viapts:
    out.append('\t(via (at %.4f %.4f) (size 0.8) (drill 0.4) (layers "F.Cu" "B.Cu") (net %d) (tstamp %s))' % (x,y,NETS[net],ts('via',net,x,y)))
block = '\n'.join(out) + '\n'
anchor = '\t(gr_rect (start 0 0)'
assert s.count(anchor) == 1
s = s.replace(anchor, block + anchor)
open(PCP, 'w').write(s)
print('EMITTED segments:', sum(len(p)-1 for (_,_,p,_) in segs), 'vias:', len(viapts))
