import re
ws = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA'
# V4A: local DSK/DQA pitch 0.5 (pad rows y -> +-1.0, +-0.5, 0)
for fp, body_y in [('TPS63031_DSK_2.5x2.0mm_P0.5mm', 1.0), ('TPD4E05U06_DQA_2x2mm_P0.5mm', 1.0)]:
    p = ws + '\\ARTHUR.pretty\\' + fp + '.kicad_mod'
    t = open(p, encoding='utf-8').read()
    # left column pads 1-5 currently at y=-0.8,-0.4,0,0.4,0.8 -> -1.0,-0.5,0,0.5,1.0 ; right 6-10 similarly
    mp = {'-0.8': '-1.0', '-0.4': '-0.5', '0.4': '0.5', '0.8': '1.0'}
    # only within pad at-lines: replace (at X -0.8) etc for pads (careful: courtyard/silk lines also contain these numbers; restrict to pad blocks)
    def fixpad(m):
        blk = m.group(0)
        for a, b in mp.items():
            blk = re.sub(r'(\(at\s+[^\s]+\s+)' + a + r'(\))', r'\g<1>' + b + r'\g<2>', blk)
        return blk
    t2, n = re.subn(r'\(pad "\d+"[\s\S]*?\n\t\)', fixpad, t)
    print(fp, 'pads touched:', n)
    open(p, 'w', encoding='utf-8').write(t2)
