"""Routing Pass 1 regression guard. Usage: python3 recover/guard_p1.py [drc_json]
Fails (exit 2) if shorting_items > 0 or tracks_crossing > 0.
Reports new-clearance delta vs clean checkpoint, unrouted, segments, vias."""
import json, sys, re
from collections import Counter
PCB='ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'
BASE_CLR=34; BASE_BRIDGE=4; BASE_HOLE=1; BASE_UNCONN=255
path=sys.argv[1] if len(sys.argv)>1 else 'drc_p1_after.json'
d=json.load(open(path))
viol=d.get('violations',[])
c=Counter(v.get('type') for v in viol)
shorts=c.get('shorting_items',0)
cross=c.get('tracks_crossing',0)
s=open(PCB).read()
nseg=s.count('(segment ')
nvia=len(re.findall(r'\(via\s',s))
nzone=len(re.findall(r'\(zone\s*\n\s*\(net ',s)) + s.count('(zone\n\t\t(net ')
# rule_area keepouts carry (keepout), not (net ...); count only copper-pour zones
nkeepout=s.count('(keepout')
unconn=len(d.get('unconnected_items',[]))
nko=sum(1 for v in viol if 'keepout' in v.get('type','').lower() or 'keepout' in v.get('description','').lower())
print(f"shorts={shorts} crossings={cross} clearance={c.get('clearance',0)} (base {BASE_CLR}) mask_bridge={c.get('solder_mask_bridge',0)} (base {BASE_BRIDGE}) hole={c.get('hole_clearance',0)} (base {BASE_HOLE}) unconnected={unconn} (base {BASE_UNCONN}) segments={nseg} vias={nvia} copper_zones={nzone} keepouts={nkeepout} keepout_flags={nko}")
ok=True
if shorts>0:
    print('GUARD FAIL: shorting_items > 0')
    for v in viol:
        if v.get('type')=='shorting_items':
            print('  ',v.get('description','')[:100],'|',' / '.join(i.get('description','?')[:50] for i in v.get('items',[])))
    ok=False
if cross>0:
    print('GUARD FAIL: tracks_crossing > 0')
    ok=False
if nzone!=0:
    print('GUARD FAIL: copper zones != 0')
    ok=False
if nkeepout!=4:
    print(f'GUARD FAIL: keepout rule areas != 4 (got {nkeepout})')
    ok=False
if nko>0:
    print('GUARD FAIL: keepout violation > 0')
    ok=False
sys.exit(0 if ok else 2)
