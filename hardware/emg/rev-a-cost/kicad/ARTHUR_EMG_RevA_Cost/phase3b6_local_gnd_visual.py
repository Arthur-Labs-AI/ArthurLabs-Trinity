from phase3b6_local_gnd_inspect import *
import xml.etree.ElementTree as ET,subprocess
from PIL import Image,ImageDraw
ns='http://www.w3.org/2000/svg';ET.register_namespace('',ns)
added=json.loads((D/'phase3b6_local_gnd_added.json').read_text())
views=[('C501',[5.7,5.6,6,6]),('U503_C503',[49,18,6,7]),('J5001',[45,28,8,6])]
images=[]
for name,view in views:
 row=[]
 for layer in ['F_Cu','B_Cu']:
  root=ET.parse(D/'phase3b6_local_gnd_native_svg'/('ARTHUR_EMG_RevA_Cost_Phase3B6_LocalGNDCandidate-'+layer+'.svg')).getroot()
  x,y,w,h=view;root.set('viewBox',f'{x} {y} {w} {h}');root.set('width',str(w*130));root.set('height',str(h*130))
  root.insert(0,ET.Element('{'+ns+'}rect',{'x':str(x),'y':str(y),'width':str(w),'height':str(h),'fill':'#15212a'}))
  for q in added:
   if q['type']=='segment' and layer=='F_Cu':
    s,e=q['start'],q['end'];ET.SubElement(root,'{'+ns+'}path',{'d':f'M{s[0]} {s[1]} L{e[0]} {e[1]}','stroke':'#ffdc63','stroke-width':str(q['width_mm']),'stroke-linecap':'round','fill':'none'})
   elif q['type']=='via':
    vx,vy=q['position'];ET.SubElement(root,'{'+ns+'}circle',{'cx':str(vx),'cy':str(vy),'r':'.275','fill':'#ffdc63'})
    ET.SubElement(root,'{'+ns+'}circle',{'cx':str(vx),'cy':str(vy),'r':'.15','fill':'#15212a'})
  path=D/f'phase3b6_local_gnd_{name}_{layer}.svg';ET.ElementTree(root).write(path,encoding='unicode')
  png=path.with_suffix('.png');subprocess.run(['rsvg-convert','-o',str(png),str(path)],check=True)
  im=Image.open(png).convert('RGB');canvas=Image.new('RGB',(im.width,im.height+40),'#15212a');canvas.paste(im,(0,40));ImageDraw.Draw(canvas).text((12,10),f'{name} / {layer.replace("_", ".")} / new GND gold',fill='white');row.append(canvas)
 pair=Image.new('RGB',(sum(i.width for i in row),max(i.height for i in row)),'#15212a');pair.paste(row[0],(0,0));pair.paste(row[1],(row[0].width,0));pair.save(D/f'phase3b6_local_gnd_{name}_review.png')
for layer in ['In1_Cu','In2_Cu']:
 path=D/'phase3b6_local_gnd_native_svg'/('ARTHUR_EMG_RevA_Cost_Phase3B6_LocalGNDCandidate-'+layer+'.svg');root=ET.parse(path).getroot();root.insert(0,ET.Element('{'+ns+'}rect',{'x':'0','y':'0','width':'55','height':'35','fill':'#15212a'}));root.set('width','1650');root.set('height','1050')
 out=D/f'phase3b6_local_gnd_{layer}_review.svg';ET.ElementTree(root).write(out,encoding='unicode');subprocess.run(['rsvg-convert','-o',str(out.with_suffix('.png')),str(out)],check=True)
print('Native KiCad copper plots rendered for visual inspection')
