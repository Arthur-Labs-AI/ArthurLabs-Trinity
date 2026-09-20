import re, collections
t = open(r'C:\Program Files\KiCad\10.0\share\kicad\footprints\RF_Module.pretty\Raytac_MDBT50Q.kicad_mod', encoding='utf-8').read()
toks = re.findall(r'\((fp_[A-Za-z]+|gr_[A-Za-z]+|pad|model|layer|tstamp|uuid|at|size|effects|font|thickness|fill|net|pinfunction|pintype|zone_connect|thermal_gap|thermal_width|attr|tags|descr)[ \n\)]', t)
c = collections.Counter(toks)
print(dict(c))
print('bytes:', len(t))
i = t.find('(courtyard')
print('courtyard ctx:', t[i-200:i+400] if i > 0 else 'NONE')
