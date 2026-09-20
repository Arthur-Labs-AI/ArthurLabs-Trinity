import re
t = open(r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA\ARTHUR.kicad_sym', encoding='utf-8').read()
for sym, start in [('BQ24074', 1495), ('TPD4E05U06', 5205), ('TPS63031', 5464), ('TPS7A2030', 5741), ('USB_C', 5941), ('MDBT50Q_1MV2', 3278), ('ARM_SWD_10', 1236), ('EMG_CONN', 2915), ('LIPO_3PIN', 3030), ('RLD_CONN', 4055), ('NMOS_INTERLOCK', 3825), ('L_BUCKBOOST', 3163)]:
    seg = t[start:start + 22000]
    nums = re.findall(r'\(number "([^"]+)"', seg)
    # cut at next top-level symbol: find '(symbol "X"' at col 1 after start+100
    print(sym + ': pins=' + str(nums[:40]))
