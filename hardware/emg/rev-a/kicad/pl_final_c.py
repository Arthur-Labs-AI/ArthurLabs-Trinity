def ts_of(s):
    import hashlib
    h = hashlib.md5(s.encode()).hexdigest()
    return h[:8] + '-' + h[8:12] + '-4' + h[13:16] + '-8' + h[16:19] + '-' + h[19:31]

def fp_instance(ref, libfp, val, x, y, rot, layer, pin2net, codeof, dnp, hide_val):
    key = libfp.split(':')[1] if ':' in libfp else libfp
    pads = PADMAP[key]
    ts = ts_of('fp' + ref)
    silk = 'F.SilkS' if layer == 'F.Cu' else 'B.SilkS'
    fab = 'F.Fab' if layer == 'F.Cu' else 'B.Fab'
    at = '\t(at %.2f %.2f%s)\n' % (x, y, '' if rot == 0 else ' %s' % rot)
    s = '\t(footprint "%s"\n' % libfp
    s += '\t\t(version 20260206)\n\t\t(generator "ARTHUR-placement")\n'
    s += '\t\t(layer "%s")\n' % layer
    s += '\t\t(tstamp %s)\n' % ts
    s += at
    s += '\t\t(descr "placement rev A")\n'
    s += '\t\t(property "Reference" "%s"\n\t\t\t(at 0 -2.2 0)\n\t\t\t(layer "%s")\n\t\t\t(effects (font (size 0.8 0.8) (thickness 0.12)))\n\t\t)\n' % (ref, silk)
    s += '\t\t(property "Value" "%s"\n\t\t\t(at 0 2.2 0)\n\t\t\t(layer "%s")\n\t\t\t%s(effects (font (size 0.8 0.8) (thickness 0.12)))\n\t\t)\n' % (val, fab, '(hide yes)\n\t\t\t' if hide_val else '')
    s += '\t\t(property "Footprint" "%s"\n\t\t\t(at 0 0 0)\n\t\t\t(hide yes)\n\t\t\t(layer "%s")\n\t\t\t(effects (font (size 1 1) (thickness 0.15)))\n\t\t)\n' % (libfp, fab)
    s += '\t\t(attr smd%s)\n' % (' dnp' if dnp else '')
    for p in pads:
        net = pin2net.get(p)
        if net is None:
            s += '\t\t(pad "%s" (net 0 "") (pinfunction "") (pintype ""))\n' % p
        else:
            s += '\t\t(pad "%s" (net %s "%s") (pinfunction "") (pintype ""))\n' % (p, codeof(net), net)
    s += '\t\t(embedded_fonts no)\n\t)\n'
    return s

def codeof(name):
    return '0'

print('final-c ok')
