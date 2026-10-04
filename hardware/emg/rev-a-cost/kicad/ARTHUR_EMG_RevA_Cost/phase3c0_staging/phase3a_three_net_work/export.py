import pcbnew,json,re,pathlib
pcbnew.SwigPyIterator.next=pcbnew.SwigPyIterator.__next__
p=pathlib.Path('ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost_Phase3A_Recovered.kicad_pcb');s=p.read_text();obs=[]
blocks=re.findall(r'\n\t\((?:segment|via)\b.*?(?=\n\t\(|\n\))',s,re.S)
for b in blocks:
 net=re.search(r'\(net "([^"]+)"\)',b).group(1)
 def xy(tag):return tuple(map(float,re.search(r'\('+tag+r' ([\d.-]+) ([\d.-]+)\)',b).groups()))
 if b.startswith('\n\t(via'):obs.append({'type':'via','p':xy('at'),'size':float(re.search(r'\(size ([\d.]+)',b).group(1)),'drill':float(re.search(r'\(drill ([\d.]+)',b).group(1)),'net':net})
 else:obs.append({'type':'track','a':xy('start'),'b':xy('end'),'w':float(re.search(r'\(width ([\d.]+)',b).group(1)),'layer':re.search(r'\(layer "([^"]+)"',b).group(1),'net':net})
b=pcbnew.LoadBoard(str(p))
for fp in b.GetFootprints():
 for pad in fp.Pads():
  bb=pad.GetBoundingBox();obs.append({'type':'pad','rect':[bb.GetX()/1e6,bb.GetY()/1e6,bb.GetRight()/1e6,bb.GetBottom()/1e6],'p':[pad.GetPosition().x/1e6,pad.GetPosition().y/1e6],'size':[pad.GetSize().x/1e6,pad.GetSize().y/1e6],'layers':[b.GetLayerName(l) for l in [pcbnew.F_Cu,pcbnew.B_Cu] if pad.IsOnLayer(l)],'net':pad.GetNetname(),'ref':fp.GetReference()})
pathlib.Path('/tmp/arthur_phase3a/obs.json').write_text(json.dumps(obs))
