t=open('ARTHUR_EMG_RevA/analog_power.kicad_sch',encoding='utf-8').read()
start=t.find('(property "Reference" "R7001"')
assert start>0
st=t.rfind('\t(symbol',0,start)
endm=t.find('(uuid "09c570b1-8bb8-40cd-b890-15c503d88f99")',start)
assert endm>0
end=t.find('\n\t)',endm)+len('\n\t)')
print('span:',st,end,'chars:',end-st)
# safety: verify span contains R7002 and AFE_PWR_GOOD and GND label at 81.28
seg=t[st:end]
assert 'R7002' in seg and 'AFE_PWR_GOOD' in seg and '81.28 170.18' in seg
t=t[:st]+t[end:]
open('ARTHUR_EMG_RevA/analog_power.kicad_sch','w',encoding='utf-8').write(t)
print('divider deleted')
