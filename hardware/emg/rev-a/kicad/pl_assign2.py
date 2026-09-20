import re
ws = r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad\ARTHUR_EMG_RevA'
files = ['power_charging.kicad_sch', 'usb_c_interlock.kicad_sch', 'analog_power.kicad_sch', 'reference_vcm.kicad_sch', 'adc.kicad_sch', 'mcu_ble.kicad_sch', 'debug.kicad_sch', 'emg_channel.kicad_sch']
allrefs = {}
for f in files:
    p = ws + '\\' + f
    t = open(p, encoding='utf-8').read()
    for m in re.finditer(r'\(property "Reference" "([^"]+)"', t):
        # find footprint prop after it
        seg = t[m.start():m.start() + 2500]
        fpm = re.search(r'\(property "Footprint" "([^"]*)"', seg)
        allrefs[m.group(1)] = (f, fpm.group(1) if fpm else '?')
for ref in sorted(allrefs):
    print(ref, '<-', allrefs[ref][0], 'fp=[' + allrefs[ref][1] + ']')
