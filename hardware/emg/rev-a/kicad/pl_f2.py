import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_f1 as F1
import math, re
def xpad(blk, X, Y, ROT, netname):
    m = re.search(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)(\s+(-?[\d.]+))?\)', blk)
    lx, ly = float(m.group(1)), float(m.group(2))
    la = float(m.group(4)) if m.group(4) else 0.0
    th = math.radians(ROT)
    wx = X + lx * math.cos(th) - ly * math.sin(th)
    wy = Y + lx * math.sin(th) + ly * math.cos(th)
    wa = (la + ROT) % 360
    newat = '(at %.4f %.4f)' % (wx, wy) if abs(wa) < 1e-9 else '(at %.4f %.4f %.1f)' % (wx, wy, wa)
    b2 = blk[:m.start()] + newat + blk[m.end():]
    code = F1.codeof(netname)
    nm = netname if netname else ''
    b2 = re.sub(r'\(net\s+\d+\s+"[^"]*"\)', '(net %s "%s")' % (code, nm), b2, count=1)
    if '(net ' not in b2:
        b2 = b2[:-1] + ' (net %s "%s"))' % (code, nm)
    lines = ['\t\t' + ln for ln in b2.splitlines()]
    return '\n'.join(lines)
print('f2 xform ok')
