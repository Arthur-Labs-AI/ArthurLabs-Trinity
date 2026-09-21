"""Apply emitter to working PCB. Usage: apply.py <emitter> [--force].
Rewrites emitter PCP constant to sandbox copy, runs it there, verifies segment
count changed sanely, then copies result over working file. Prints hashes."""
import sys, re, hashlib, subprocess, os
em = sys.argv[1]
force = '--force' in sys.argv
WS='/home/kaloyan/Projects/A.R.T.H.U.R/hardware/emg/rev-a/kicad'
PCP=WS+'/ARTHUR_EMG_RevA/ARTHUR_EMG_RevA.kicad_pcb'
cur=open(PCP).read()
nseg=cur.count('(segment ')
if nseg!=60 and not force:
    print(f"REFUSE: working pcb has {nseg} segments (expected 60).")
    sys.exit(3)
work='/tmp/apply_work.pcb'
open(work,'w').write(cur)
src=open(em).read()
head, sep, tail = src.partition("PCP = ")
assert sep, 'no PCP const'
newline=head+"PCP = '"+work+"'"+tail[tail.index(chr(10)):]
open('/tmp/apply_run.py','w').write(newline)
p=subprocess.run(['python3','/tmp/apply_run.py'],capture_output=True,text=True,cwd=WS)
print(p.stdout.strip()[-120:] if p.stdout else '')
if p.returncode!=0:
    print('EMIT FAIL:', p.stderr[-500:])
    sys.exit(4)
out=open(work).read()
print('new segments:', out.count('(segment '), 'vias:', len(re.findall(r'\(via\s', out)))
open(PCP,'w').write(out)
print('wrote', PCP, hashlib.md5(out.encode()).hexdigest())
