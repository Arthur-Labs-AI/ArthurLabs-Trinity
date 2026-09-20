import sys
sys.path.insert(0, r'D:\A.R.T.H.U.R\hardware\emg\rev-a\kicad')
import pl_v2 as V2
import pl_v2b as VB
import re
def mirror_block(blk):
    def rep_pt(m):
        g = m.group(0)
        nums = re.findall(r'-?[\d.]+', g)
        if g.startswith('(at') and len(nums) >= 2:
            x = -float(nums[0])
            rest = g[g.find(nums[0]) + len(nums[0]):]
            rest2 = rest.replace(nums[1], str(-float(nums[1])) if False else rest, 1)
            return '(at %s%s' % (x, rest)
        return g
    return blk
print('v2c stub')
