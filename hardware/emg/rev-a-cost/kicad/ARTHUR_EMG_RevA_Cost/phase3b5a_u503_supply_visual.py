import pcbnew as p,pathlib,json
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent;b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5A_U503SupplyCandidate.kicad_pcb'));new={x['uuid'] for x in json.loads((D/'phase3b5a_u503_supply_added.json').read_text())}
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
for name,view,width,height in [('local',[43,18,12,9],1400,1050),('authority',[26,0,29,30],1100,1138)]:
 x,y,w,h=view;parts=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{x} {y} {w} {h}"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#16202a"/>']
 parts.append('<path d="M0 0 H55 V35 H0 Z" stroke="#eee" stroke-width=".05" fill="none"/>')
 for t in sorted(b.GetTracks(),key=lambda t:t.m_Uuid.AsString() in new):
  s,e=xy(t.GetStart()),xy(t.GetEnd());added=t.m_Uuid.AsString() in new;color='#ffcc50' if added else '#bd8ad9' if t.GetNetname()=='VCM' else '#ec8983' if t.GetNetname()=='Net-(U503A-+)' else '#56c891' if t.GetNetname()=='GND' else '#6680af';opacity=1 if added or name=='local' else .55
  if isinstance(t,p.PCB_VIA):parts.append(f'<circle cx="{s[0]}" cy="{s[1]}" r="{p.ToMM(t.GetWidth(p.F_Cu))/2}" fill="{color}" opacity="{opacity}"/><circle cx="{s[0]}" cy="{s[1]}" r="{p.ToMM(t.GetDrillValue())/2}" fill="#16202a"/>')
  else:parts.append(f'<path d="M{s[0]} {s[1]} L{e[0]} {e[1]}" stroke="{color}" stroke-width="{p.ToMM(t.GetWidth())}" stroke-linecap="round" opacity="{opacity}" stroke-dasharray="{0 if t.GetLayer()==p.F_Cu else .12}"/>')
 for f in b.GetFootprints():
  for pad in f.Pads():
   x,y=xy(pad.GetPosition());w,h=xy(pad.GetSize());color='#ffcc50' if f.GetReference()+'.'+pad.GetNumber() in ['U503.4','C503.2','R5003.2','C502.2'] else '#bd8ad9' if pad.GetNetname()=='VCM' else '#ec8983' if pad.GetNetname()=='Net-(U503A-+)' else '#56c891' if pad.GetNetname()=='GND' else '#a1a8b3'
   parts.append(f'<rect x="{x-w/2}" y="{y-h/2}" width="{w}" height="{h}" rx=".04" fill="{color}" transform="rotate({-pad.GetOrientationDegrees()} {x} {y})" opacity="{1 if name=="local" else .65}"/>')
 parts.append('</svg>');(D/('phase3b5a_u503_supply_'+name+'.svg')).write_text(''.join(parts))
