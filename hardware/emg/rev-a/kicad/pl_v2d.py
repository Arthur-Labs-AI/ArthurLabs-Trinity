import re
def xform_num_block(blk, bottom):
    if not bottom:
        return blk
    out = []
    i = 0
    L = len(blk)
    while i < L:
        if blk[i] == '"':
            j = blk.find('"', i + 1)
            if j < 0:
                j = L - 1
            out.append(blk[i:j + 1])
            i = j + 1
            continue
        m = re.match(r'\(at\s+(-?[\d.]+)\s+(-?[\d.]+)', blk[i:])
        if m:
            out.append('(at %s %s' % (-float(m.group(1)), m.group(2)))
            i += m.end()
            continue
        m = re.match(r'\(start\s+(-?[\d.]+)\s+(-?[\d.]+)\)', blk[i:])
        if m:
            out.append('(start %s %s)' % (-float(m.group(1)), m.group(2)))
            i += m.end()
            continue
        m = re.match(r'\(end\s+(-?[\d.]+)\s+(-?[\d.]+)\)', blk[i:])
        if m:
            out.append('(end %s %s)' % (-float(m.group(1)), m.group(2)))
            i += m.end()
            continue
        m = re.match(r'\(xy\s+(-?[\d.]+)\s+(-?[\d.]+)\)', blk[i:])
        if m:
            out.append('(xy %s %s)' % (-float(m.group(1)), m.group(2)))
            i += m.end()
            continue
        m = re.match(r'\(center\s+(-?[\d.]+)\s+(-?[\d.]+)\)', blk[i:])
        if m:
            out.append('(center %s %s)' % (-float(m.group(1)), m.group(2)))
            i += m.end()
            continue
        out.append(blk[i])
        i += 1
    return ''.join(out)
LSWAP = {'F.Cu': 'B.Cu', 'B.Cu': 'F.Cu', 'F.SilkS': 'B.SilkS', 'B.SilkS': 'F.SilkS', 'F.Mask': 'B.Mask', 'B.Mask': 'F.Mask', 'F.Paste': 'B.Paste', 'B.Paste': 'F.Paste', 'F.CrtYd': 'B.CrtYd', 'B.CrtYd': 'F.CrtYd', 'F.Fab': 'B.Fab', 'B.Fab': 'F.Fab'}
def swap_layers(blk):
    def rep(m):
        return '"' + LSWAP.get(m.group(1), m.group(1)) + '"'
    return re.sub(r'"([FB]\.[A-Za-z]+)"', rep, blk)
print('v2d ok')
