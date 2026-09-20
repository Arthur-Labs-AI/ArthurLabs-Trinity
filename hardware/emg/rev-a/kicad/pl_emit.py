import json, re, uuid
D = json.load(open(r'C:\Users\nikol\AppData\Local\Temp\dsh-217e9p\pcbdata.json'))
nets = D['nets']; name2code = D['name2code']; pins = D['comp_pins']
print('emit start', len(nets), len(pins))
