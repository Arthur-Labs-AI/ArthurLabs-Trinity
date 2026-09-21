"""Audit 14 Phase 2: exact pocket geometry map (copper/body/courtyard, CW rotation)."""
import re
s=open('ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb').read()
starts=[m.start() for m in re.finditer(r'\(footprint "', s)]
FUN={'U6001':'ADS1294','C6001':'VREF 10u bulk (B.Cu)','C6002':'VREF 0.1u HF (B.Cu)','C6003':'VCAP1 22u','C6004':'VCAP2 1u','C6005':'VCAP3 1u','C6006':'VCAP4 1u','R103':'R_BIAS CH1_P','R104':'R_BIAS CH1_N','R203':'R_BIAS CH2_P','R204':'R_BIAS CH2_N','R303':'R_BIAS CH3_P','R304':'R_BIAS CH3_N','R403':'R_BIAS CH4_P','R404':'R_BIAS CH4_N','R5001':'RLD FB 1M','C5001':'RLD FB 1.5nF','R5002':'RLD safety 100k','J8001':'SWD/debug (B.Cu)','TP602':'VCM TP','TP603':'RLDOUT TP (deferred)','C201':'C_DIFF CH2 (FROZEN)','R202':'R_SER CH2_N (FROZEN)','C6007':'AVDD bypass','C6008':'DVDD bypass'}
want=set(FUN)|{'R101','R102','C101','R201','C301','R301','R302'}
print(f"{'ref':<7}{'function':<24}{'pkg':<8}{'(x,y,rot,layer)':<22}{'copper bbox':<34}{'pins'}")
for k,st in enumerate(starts):
    e=starts[k+1] if k+1<len(starts) else len(s)
    blk=s[st:e]
    m=re.search(r'\(property "Reference" "([^"]+)"', blk)
    if not m or m.group(1) not in want: continue
    ref=m.group(1)
    lib=re.search(r'\(footprint "([^"]+)"', blk).group(1).split(':')[-1]
    a=re.search(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)([^)]*)\)', blk[:800])
    cx,cy=float(a.group(1)),float(a.group(2))
    rot=90 if ' 90' in a.group(3) else 0
    lay=re.search(r'\(layer "([^"]+)"\)', blk[:400]).group(1)
    cxs,cys=[],[]
    pads=[]
    idx=0
    while True:
        j=blk.find('(pad "', idx)
        if j<0: break
        seg=blk[j:j+500].replace(chr(10),' ')
        m2=re.search(r'\(pad\s+"([^"]+)".*?\(at\s+(-?[\d.]+)\s+(-?[\d.]+)[^\)]*\).*?\(size\s+(-?[\d.]+)\s+(-?[\d.]+)[^\)]*\).*?\(net\s+\d+\s+"([^"]*)"\)', seg)
        if m2:
            ox,oy=float(m2.group(2)),float(m2.group(3))
            if rot==90: ox,oy=oy,-ox
            hw,hh=float(m2.group(4))/2,float(m2.group(5))/2
            if rot==90: hw,hh=hh,hw
            px,py=cx+ox,cy+oy
            cxs+=[px-hw,px+hw]; cys+=[py-hh,py+hh]
            pads.append(f"{m2.group(1)}:{m2.group(6)}")
        idx=j+6
    # courtyard bbox from fp_rect on CrtYd
    kxs,kys=[],[]
    for mm in re.finditer(r'\(fp_rect\s+\(start (-?[\d.]+) (-?[\d.]+)\)\s+\(end (-?[\d.]+) (-?[\d.]+)\)[^\n]*\(layer "([^"]+)"\)', blk):
        if 'CrtYd' in mm.group(5):
            kxs+=[cx+float(mm.group(1)),cx+float(mm.group(3))]; kys+=[cy+float(mm.group(2)),cy+float(mm.group(4))]
    copper=f"x[{min(cxs):.2f},{max(cxs):.2f}] y[{min(cys):.2f},{max(cys):.2f}]" if cxs else '-'
    court=f"x[{min(kxs):.2f},{max(kxs):.2f}] y[{min(kys):.2f},{max(kys):.2f}]" if kxs else '-'
    print(f"{ref:<7}{FUN.get(ref,'?'):<24}{lib:<8}({cx},{cy},{rot},{lay})")
    print(f"  copper {copper}")
    print(f"  court  {court}")
    print(f"  pads   {', '.join(pads)}")
