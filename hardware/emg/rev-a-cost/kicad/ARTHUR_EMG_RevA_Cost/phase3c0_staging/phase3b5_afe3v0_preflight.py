import pcbnew as p,pathlib,json,hashlib,shutil,collections,math
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;BASE='ARTHUR_EMG_RevA_Cost_Phase3B4_RLDClean';CAND='ARTHUR_EMG_RevA_Cost_Phase3B5_AFE3V0Candidate'
EXPECTED='14c41b66ab073d8f9e4891cd979d336f404ffbfefe862ff217cee983cd2b3f9a'
def sha(n):return hashlib.sha256((D/n).read_bytes()).hexdigest()
assert sha(BASE+'.kicad_pcb')==EXPECTED
b=p.LoadBoard(str(D/(BASE+'.kicad_pcb')));b.BuildConnectivity();con=b.GetConnectivity()
def uid(t):return t.m_Uuid.AsString()
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
pads={f.GetReference()+'.'+pad.GetNumber():pad for f in b.GetFootprints() for pad in f.Pads()};target=pads['U503.4'];net=target.GetNetCode();allitems=list(b.GetTracks())+list(pads.values())
foreign=[]
for t in allitems:
 if t.GetNetCode()==net or not t.GetLayerSet().Contains(p.F_Cu):continue
 box=t.GetBoundingBox()
 if p.ToMM(box.GetRight())<43.5 or p.ToMM(box.GetLeft())>48 or p.ToMM(box.GetBottom())<18.5 or p.ToMM(box.GetTop())>22.5:continue
 foreign.append((t,t.GetEffectiveShape(p.F_Cu)))
# Exhaustive local connected-component preflight at 0.025mm grid spacing.
# The enclosed component does not approach the chosen search domain boundary.
step=.025;source=(round(45.65/step),round(20.5/step));reachresults=[]
for width in [.4,.1]:
 clearance=p.FromMM(.2+width/2);cache={}
 def allowed(k):
  if k not in cache:
   x,y=k[0]*step,k[1]*step
   cache[k]=43.5<x<48 and 18.5<y<22.5 and not any(shape.Collide(p.VECTOR2I(p.FromMM(x),p.FromMM(y)),clearance) for _,shape in foreign)
  return cache[k]
 assert allowed(source)
 seen={source};queue=collections.deque([source])
 while queue:
  k=queue.popleft()
  for dx,dy in [(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)]:
   z=(k[0]+dx,k[1]+dy)
   if z not in seen and allowed(z):seen.add(z);queue.append(z)
 viaforeign=[];vianopad=[]
 for k in seen:
  q=p.VECTOR2I(p.FromMM(k[0]*step),p.FromMM(k[1]*step))
  if any(shape.Collide(q,p.FromMM(.25+.2)) for _,shape in foreign):continue
  viaforeign.append(k)
  if not any(pad.GetEffectiveShape(p.F_Cu).Collide(q,p.FromMM(.25)) for pad in pads.values() if pad.GetLayerSet().Contains(p.F_Cu)):vianopad.append(k)
 bounds=[min(k[0]*step for k in seen),max(k[0]*step for k in seen),min(k[1]*step for k in seen),max(k[1]*step for k in seen)]
 assert bounds[0]>44 and bounds[1]<47 and bounds[2]>20 and bounds[3]<21
 assert not viaforeign and not vianopad
 reachresults.append({'width_mm':width,'clearance_mm':.2,'grid_mm':step,'reachable_centers':len(seen),'reachable_bbox_xy_mm':bounds,'foreign_clearance_legal_min_0_5mm_via_centers':len(viaforeign),'legal_no_via_in_pad_centers':len(vianopad),'reaches_open_routing_area':False})
components={}
for k,pad in pads.items():
 if pad.GetNetname()=='AFE_3V0':components[k]=sorted({k}|{x.GetParentFootprint().GetReference()+'.'+x.GetNumber() for x in con.GetConnectedItems(pad) if isinstance(x,p.PAD)})
assert len({tuple(x) for x in components.values()})==18
existing=[{'uuid':uid(t),'net':t.GetNetname(),'type':t.GetClass(),'start':xy(t.GetStart()),'end':xy(t.GetEnd()),'layer':b.GetLayerName(t.GetLayer()),'width_mm':p.ToMM(t.GetWidth(p.F_Cu) if isinstance(t,p.PCB_VIA) else t.GetWidth())} for t in b.GetTracks()]
protected={f.name:sha(f.name) for f in D.iterdir() if f.is_file() and (f.name in ['AGENTS.md','PHASE3A_ROUTING_FREEZE.md','PHASE3B_ROUTING_DISCOVERY.md','phase3a_routing_freeze.json','ARTHUR_EMG_RevA_Cost.kicad_pcb'] or any(x in f.name for x in ['Phase3B1_','Phase3B2_','Phase3B3_','Phase3B4_']) or f.name.startswith(('phase3b1_','phase3b2_','phase3b3_','phase3b4_','PHASE3B1_','PHASE3B2_','PHASE3B3_','PHASE3B4_')))}
proof={'upper_pad':'U503.3','upper_pad_bottom_y_mm':20.06,'lower_pad':'U503.5','lower_pad_top_y_mm':20.94,'reference_trunk_right_edge_x_mm':44.625,'vcm_vertical_left_edge_x_mm':46.675,'pad_left_x_mm':44.925,'pad_right_x_mm':46.375,'side_open_gap_mm':.3,'minimum_track_mm':.1,'required_gap_minimum_track_two_clearances_mm':.5,'minimum_via_diameter_mm':.5,'minimum_drill_mm':.3,'minimum_via_vertical_need_mm':.9,'available_between_upper_lower_pads_mm':.88}
proposal={'authorization_required':True,'original_frozen_vcm_segment_uuid':'30a501c9-ab5c-4380-ba9f-44465f57214b','original_path':[[46.75,19.2],[46.75,21.15]],'proposed_replacement_path':[[46.75,19.2],[47.5,19.2],[47.5,21.15],[46.75,21.15]],'width_mm':.15,'original_length_mm':1.95,'proposed_length_mm':3.45,'proposed_supply_via_center':[46.9,20.5],'proposed_supply_via_diameter_mm':.55,'proposed_supply_via_drill_mm':.3,'proposed_supply_track_width_mm':.4,'proposal_applied':False,'whole_board_proposal_drc_verified':False}
# Candidate is deliberately a byte-identical inspection copy: no routing or frozen edits.
for ext in ['.kicad_pcb','.kicad_pro','.kicad_dru']:shutil.copyfile(D/(BASE+ext),D/(CAND+ext))
out={'authoritative_input':BASE+'.kicad_pcb','accepted_input_sha256':EXPECTED,'candidate_sha256':sha(CAND+'.kicad_pcb'),'status':'BLOCKED AT CHECKPOINT A; NO PCB ROUTING CHANGES','local_preflight':reachresults,'analytic_gap_proof':proof,'proposed_minimum_frozen_exception':proposal,'afe_pad_components':components,'afe_total_groups_before':18,'afe_total_groups_after':18,'afe_missing_pairs_before':17,'afe_missing_pairs_after':17,'existing_tracks_and_vias':existing,'protected_file_sha256':protected,'added_track_length_mm':0,'added_track_segments':0,'added_vias':0,'checkpoints':{'A':'BLOCKED: U503.4 cannot escape frozen enclosure','B':'NOT STARTED','C':'NOT STARTED','D':'NOT STARTED'},'afe_3v0_quiet_core_complete':False,'ready_to_freeze_3b5':False}
(D/'phase3b5_afe3v0_baseline_geometry.json').write_text(json.dumps(out,indent=2))
print(json.dumps(reachresults,indent=2));print('Stopped at Checkpoint A. No routing changes.')
# Actual copper overview with proposed exception displayed separately as an annotation only.
parts=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="950" viewBox="43.8 18.8 4.5 3.05"><rect x="43.8" y="18.8" width="4.5" height="3.05" fill="#16202a"/>']
for t in b.GetTracks():
 if t.GetLayer()!=p.F_Cu and not isinstance(t,p.PCB_VIA):continue
 s,e=xy(t.GetStart()),xy(t.GetEnd());color='#b991e1' if t.GetNetname()=='VCM' else '#e58681' if t.GetNetname()=='Net-(U503A-+)' else '#51d88a' if t.GetNetname()=='GND' else '#7786a6'
 if isinstance(t,p.PCB_VIA):parts.append(f'<circle cx="{s[0]}" cy="{s[1]}" r="{p.ToMM(t.GetWidth(p.F_Cu))/2}" fill="{color}"/><circle cx="{s[0]}" cy="{s[1]}" r="{p.ToMM(t.GetDrillValue())/2}" fill="#16202a"/>')
 else:parts.append(f'<path d="M{s[0]} {s[1]} L{e[0]} {e[1]}" stroke="{color}" stroke-width="{p.ToMM(t.GetWidth())}"/>')
for k,pad in pads.items():
 x,y=xy(pad.GetPosition());w,h=xy(pad.GetSize());color='#ffe36d' if k=='U503.4' else '#b991e1' if pad.GetNetname()=='VCM' else '#e58681' if pad.GetNetname()=='Net-(U503A-+)' else '#51d88a' if pad.GetNetname()=='GND' else '#b1b5bd'
 parts.append(f'<rect x="{x-w/2}" y="{y-h/2}" width="{w}" height="{h}" rx=".05" fill="{color}" transform="rotate({-pad.GetOrientationDegrees()} {x} {y})"/>')
 if k.startswith('U503.') and pad.GetNumber() in ['2','3','4','5','6']:parts.append(f'<text x="{x}" y="{y+.055}" font-size=".16" text-anchor="middle" fill="#16202a">{k}</text>')
parts.append('<path d="M46.75 19.2 L47.5 19.2 L47.5 21.15 L46.75 21.15" stroke="#64cde8" stroke-width=".08" stroke-dasharray=".08" fill="none"/><circle cx="46.9" cy="20.5" r=".275" stroke="#64cde8" stroke-width=".04" stroke-dasharray=".05" fill="none"/><text x="47.05" y="21.65" fill="#64cde8" font-size=".12" text-anchor="middle">Dashed cyan: unapplied exception proposal</text></svg>')
(D/'phase3b5_afe3v0_blocker.svg').write_text(''.join(parts))
