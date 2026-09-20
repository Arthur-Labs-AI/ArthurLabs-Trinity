ws = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA'
import glob
for p in glob.glob(ws + '\\*.kicad_sch'):
    t = open(p, encoding='utf-8').read()
    t2 = t.replace('JST_PH_S2B-PH-SM4-TB_1x02_P2.00mm_Horizontal', 'JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal')
    t2 = t2.replace('JST_PH_S3B-PH-SM4-TB_1x03_P2.00mm_Horizontal', 'JST_PH_S3B-PH-SM4-TB_1x03-1MP_P2.00mm_Horizontal')
    if t2 != t:
        open(p, 'w', encoding='utf-8').write(t2)
        print('fixed', p.split(chr(92))[-1])
