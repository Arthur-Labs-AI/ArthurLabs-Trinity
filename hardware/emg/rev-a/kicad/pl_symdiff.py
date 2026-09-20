import re
lib = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.kicad_sym', encoding='utf-8').read()
emb = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\adc.kicad_sch', encoding='utf-8').read()
def norm(s):
    s = re.sub(r'\s+', ' ', s)
    return s.strip()
# extract library TP_TEST block: from '\t(symbol "TP_TEST"' to matching close at same indent (next line starting '\t(symbol "' or '\t)\n)')
li = lib.find('\t(symbol "TP_TEST"')
# find end: the '\t)' that closes it = search for '\n\t)\n)' (symbol close + lib close)
le = lib.find('\n\t)\n)', li) + len('\n\t)')
libblk = lib[li:le]
ei = emb.find('\t(symbol "ARTHUR:TP_TEST"')
ee = emb.find('\n\t)\n', ei) + len('\n\t)')
embblk = emb[ei:ee]
print('LIB:')
print(norm(libblk))
print('EMB:')
print(norm(embblk))
