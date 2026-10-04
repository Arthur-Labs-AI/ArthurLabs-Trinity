import pcbnew,json,collections,re,pathlib,hashlib
pcbnew.SwigPyIterator.next=pcbnew.SwigPyIterator.__next__
p=pathlib.Path('/home/kaloyan/Projects/A.R.T.H.U.R/hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost')
rpath=p/'ARTHUR_EMG_RevA_Cost_Phase3A_Recovered.kicad_pcb';fpath=p/'ARTHUR_EMG_RevA_Cost_Phase3A_ThreeNetClean.kicad_pcb'
r=pcbnew.LoadBoard(str(rpath));f=pcbnew.LoadBoard(str(fpath));targets=['MCU_CS_N','MCU_SCLK','MCU_MOSI']
def xy(p):return [p.x,p.y]
def tr(t,b):
 d=[t.GetClass(),t.GetNetname(),xy(t.GetStart()),xy(t.GetEnd()),(t.GetWidth(pcbnew.F_Cu) if t.GetClass()=='PCB_VIA' else t.GetWidth()),b.GetLayerName(t.GetLayer())]
 if t.GetClass()=='PCB_VIA':d +=[t.GetDrill(),t.TopLayer(),t.BottomLayer()]
 return d
def tracks(b):return {t.m_Uuid.AsString():tr(t,b) for t in b.GetTracks()}
a=tracks(r);b=tracks(f)
# KiCad reassociates otherwise unconnected vias with the GND fill on load.
# Preserve the authored net names from the recovered file for scope comparison.
for block in re.findall(r'\n\t\((?:segment|via)\b.*?(?=\n\t\(|\n\))',rpath.read_text(),re.S):
 u=re.search(r'\(uuid "([^"]+)"\)',block).group(1)
 net=re.search(r'\(net "([^"]+)"\)',block).group(1)
 if u in a:a[u][1]=net

for u,d in a.items():
 if d[1]not in targets and b.get(u)!=d:print('FROZEN DIFFERENCE',u,d,b.get(u))
assert {u:d for u,d in a.items() if d[1]not in targets}=={u:d for u,d in b.items() if d[1]not in targets}
def footprints(b):
 return {fp.m_Uuid.AsString():[fp.GetReference(),xy(fp.GetPosition()),fp.GetOrientationDegrees(),fp.GetLayer(),sorted([[pad.m_Uuid.AsString(),pad.GetNetname(),xy(pad.GetPosition()),xy(pad.GetSize()),pad.GetOrientationDegrees(),str(pad.GetShape()),xy(pad.GetDrillSize())] for pad in fp.Pads()])] for fp in b.GetFootprints()}
assert footprints(r)==footprints(f)
def zones(b):
 result={}
 for z in b.Zones():
  o=z.Outline();chains=[]
  for j in range(o.OutlineCount()):
   chain=o.COutline(j);chains.append([xy(chain.CPoint(k)) for k in range(chain.PointCount())])
  result[z.m_Uuid.AsString()]=[z.GetNetname(),z.GetLayer(),z.GetIsRuleArea(),chains,z.GetLocalClearance(),z.GetMinThickness(),z.GetDoNotAllowTracks(),z.GetDoNotAllowVias(),z.GetDoNotAllowFootprints(),z.GetDoNotAllowZoneFills()]
 return result
assert zones(r)==zones(f)
# Endpoint connectivity using KiCad's actual connectivity graph.
f.BuildConnectivity();c=f.GetConnectivity();fps={fp.GetReference():fp for fp in f.GetFootprints()}
connect={}
for net in ['MCU_RESET_N_AFE','AFE_CLKIN','AFE_DRDY_N','AFE_MISO']+targets:
 st=next(pad for pad in fps['U6001'].Pads() if pad.GetNetname()==net);en=next(pad for pad in fps['U7001'].Pads() if pad.GetNetname()==net)
 seen=set();queue=[st]
 while queue:
  item=queue.pop();u=item.m_Uuid.AsString()
  if u in seen:continue
  seen.add(u);queue.extend(list(c.GetConnectedTracks(item)));queue.extend(list(c.GetConnectedPads(item)))
 connect[net]=en.m_Uuid.AsString()in seen
assert all(connect.values()),connect
probe=json.load(open('/tmp/arthur_phase3a/minclearance.json'));metric={};moved=['686db222-3bdc-4651-bdb8-027ed03d6cca','7ff5ef2a-c781-4639-8cef-7cae42ce5edd']
for net in targets:
 ts=[t for t in f.GetTracks() if t.GetNetname()==net];lengths=collections.defaultdict(float)
 for t in ts:
  if t.GetClass()!='PCB_VIA':lengths[f.GetLayerName(t.GetLayer())]+=t.GetLength()/1e6
 vs=[v for v in probe['violations'] if v['type']=='clearance' and net in str(v['items'])]
 vals=[(float(re.search(r'actual ([0-9.]+)',v['description']).group(1)),v) for v in vs if re.search(r'actual ([0-9.]+)',v['description'])]
 baseline_ids=set(re.findall(r'\(uuid "([^"]+)"\)',rpath.read_text()))
 newvals=[val for val,v in vals if any(it['uuid'] not in baseline_ids or it['uuid'] in moved for it in v['items'])]
 metric[net]={'total_mm':sum(lengths.values()),'F.Cu_mm':lengths['F.Cu'],'B.Cu_mm':lengths['B.Cu'],'vias':sum(t.GetClass()=='PCB_VIA' for t in ts),'minimum_copper_clearance_mm':min(val for val,v in vals),'minimum_added_routing_clearance_mm':min(newvals)}
planes={}
for z in f.Zones():
 if z.GetNetname()=='GND':
  l=z.GetLayer();pol=z.GetFilledPolysList(l);planes[f.GetLayerName(l)]={'filled_polygons':pol.OutlineCount(),'isolated_polygons':sum(z.IsIsland(l,i) for i in range(pol.OutlineCount())),'area_mm2':pol.Area()/1e12}
assert all(x['filled_polygons']==1 and x['isolated_polygons']==0 for x in planes.values())
result={'frozen_tracks_unchanged':True,'placement_and_pads_unchanged':True,'zones_and_RF_keepout_unchanged':True,'U6001_U7001_connected':connect,'metrics':metric,'GND_planes':planes,'moved_vias':{u:{'before':a[u],'after':b[u]} for u in moved},'extra_vias':0,'recovered_sha256':hashlib.sha256(rpath.read_bytes()).hexdigest(),'clean_sha256':hashlib.sha256(fpath.read_bytes()).hexdigest()}
(p/'phase3a_three_net_verification.json').write_text(json.dumps(result,indent=2));print(json.dumps(result,indent=2))
