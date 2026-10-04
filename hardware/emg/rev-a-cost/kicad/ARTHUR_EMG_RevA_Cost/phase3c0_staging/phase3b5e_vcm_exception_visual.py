import pcbnew as p,pathlib,json
p.SwigPyIterator.next=p.SwigPyIterator.__next__
D=pathlib.Path(__file__).resolve().parent
b=p.LoadBoard(str(D/'ARTHUR_EMG_RevA_Cost_Phase3B5E_VCMExceptionCandidate.kicad_pcb'))
def xy(v):return [p.ToMM(v.x),p.ToMM(v.y)]
def uid(t):return t.m_Uuid.AsString()
added=json.loads((D/'phase3b5e_vcm_exception_added.json').read_text())['added_uuids']
pads={f.GetReference()+'.'+pad.GetNumber():pad for f in b.GetFootprints() for pad in f.Pads()}
# Actual copper overview with proposed exception displayed separately as an annotation only.
parts=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="950" viewBox="43.8 18.8 4.5 3.05"><rect x="43.8" y="18.8" width="4.5" height="3.05" fill="#16202a"/>']
for t in b.GetTracks():
 if t.GetLayer()!=p.F_Cu and not isinstance(t,p.PCB_VIA):continue
 s,e=xy(t.GetStart()),xy(t.GetEnd());color='#ffaf55' if uid(t) in added else '#b991e1' if t.GetNetname()=='VCM' else '#e58681' if t.GetNetname()=='Net-(U503A-+)' else '#51d88a' if t.GetNetname()=='GND' else '#7786a6'
 if isinstance(t,p.PCB_VIA):parts.append(f'<circle cx="{s[0]}" cy="{s[1]}" r="{p.ToMM(t.GetWidth(p.F_Cu))/2}" fill="{color}"/><circle cx="{s[0]}" cy="{s[1]}" r="{p.ToMM(t.GetDrillValue())/2}" fill="#16202a"/>')
 else:parts.append(f'<path d="M{s[0]} {s[1]} L{e[0]} {e[1]}" stroke="{color}" stroke-width="{p.ToMM(t.GetWidth())}"/>')
for k,pad in pads.items():
 x,y=xy(pad.GetPosition());w,h=xy(pad.GetSize());color='#ffe36d' if k=='U503.4' else '#b991e1' if pad.GetNetname()=='VCM' else '#e58681' if pad.GetNetname()=='Net-(U503A-+)' else '#51d88a' if pad.GetNetname()=='GND' else '#b1b5bd'
 parts.append(f'<rect x="{x-w/2}" y="{y-h/2}" width="{w}" height="{h}" rx=".05" fill="{color}" transform="rotate({-pad.GetOrientationDegrees()} {x} {y})"/>')
 if k.startswith('U503.') and pad.GetNumber() in ['2','3','4','5','6']:parts.append(f'<text x="{x}" y="{y+.055}" font-size=".16" text-anchor="middle" fill="#16202a">{k}</text>')
parts.append('<text x="46.05" y="21.75" fill="#ffaf55" font-size=".12" text-anchor="middle">Orange: applied VCM exception; no supply routing added</text></svg>')
(D/'phase3b5e_vcm_exception_overview.svg').write_text(''.join(parts))
