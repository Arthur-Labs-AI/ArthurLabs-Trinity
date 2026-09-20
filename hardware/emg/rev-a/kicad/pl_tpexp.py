import re
p = r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\tptest.sch'
t = open(p, encoding='utf-8').read()
# remove embedded TP_TEST block (from tab-symbol line to its close + blank)
pat = re.compile(r'\t\(symbol "ARTHUR:TP_TEST"\n(?:.*\n)*?\t\)\n')
t, n = pat.subn('', t, count=1)
print('embedded removed:', n)
open(p, 'w', encoding='utf-8').write(t)
