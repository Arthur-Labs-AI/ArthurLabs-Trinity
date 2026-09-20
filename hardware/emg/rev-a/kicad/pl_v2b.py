import re
LSWAP = {'F.Cu': 'B.Cu', 'B.Cu': 'F.Cu', 'F.SilkS': 'B.SilkS', 'B.SilkS': 'F.SilkS', 'F.Mask': 'B.Mask', 'B.Mask': 'F.Mask', 'F.Paste': 'B.Paste', 'B.Paste': 'F.Paste', 'F.CrtYd': 'B.CrtYd', 'B.CrtYd': 'F.CrtYd', 'F.Fab': 'B.Fab', 'B.Fab': 'F.Fab'}
COORD = re.compile(r'\(start\s+(-?[\d.]+)\s+(-?[\d.]+)\)|\(end\s+(-?[\d.]+)\s+(-?[\d.]+)\)|\(xy\s+(-?[\d.]+)\s+(-?[\d.]+)\)|\(at\s+(-?[\d.]+)\s+(-?[\d.]+)(\s+(-?[\d.]+))?\)|\(center\s+(-?[\d.]+)\s+(-?[\d.]+)\)')
print('v2b helpers ok')
