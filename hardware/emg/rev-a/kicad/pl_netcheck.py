import json
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pcbdata.json'))
N2C = D['name2code']
PINS = D['comp_pins']
for ref in ['U2001', 'U4001', 'U3001', 'J3001', 'U7001', 'J8001', 'L4001', 'Q3001']:
    print(ref, PINS.get(ref))
