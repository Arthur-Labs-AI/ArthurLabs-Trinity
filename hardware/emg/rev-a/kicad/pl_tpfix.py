ws = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA'
X0, X1 = '205', '205.74'
Y0, ST = 38.10, 12.70
def f(v):
    s = '%.2f' % v
    return s
JOBS = {
    'adc.kicad_sch': [('TP601', 40, 0), ('TP602', 55, 1), ('TP603', 70, 2), ('TP604', 85, 3), ('TP605', 100, 4), ('TP606', 115, 5), ('TP607', 130, 6), ('TP608', 145, 7), ('TP609', 160, 8), ('TP610', 175, 9), ('TP611', 190, 10)],
    'analog_power.kicad_sch': [('TP401', 40, 0), ('TP402', 55, 1)],
    'power_charging.kicad_sch': [('TP201', 40, 0)],
    'emg_channel.kicad_sch': [('TP101', 40, 0), ('TP102', 55, 1)],
}
for fn, jobs in JOBS.items():
    p = ws + '\\' + fn
    t = open(p, encoding='utf-8').read()
    for ref, oy, i in jobs:
        ny = Y0 + i * ST
        subs = [
            ('(at %s %s 0)' % (X0, oy), '(at %s %s 0)' % (X1, f(ny))),
            ('(at %s %s 0)' % (X0, f(oy - 12.7)), '(at %s %s 0)' % (X1, f(ny - 12.7))),
            ('(at %s %s 0)' % (X0, f(oy + 12.7)), '(at %s %s 0)' % (X1, f(ny + 12.7))),
            ('(at %s %s 0)' % (X0, f(oy - 3.81)), '(at %s %s 0)' % (X1, f(ny + 3.81))),
        ]
        for a, b in subs:
            c = t.count(a)
            assert c >= 1, (fn, ref, a)
            # instance-at and footprint-at share the same string; both must move. label-at appears twice (label+intersheetrefs)
            t = t.replace(a, b)
    open(p, 'w', encoding='utf-8').write(t)
    print(fn, 'repositioned', len(jobs))
