import pcbnew, subprocess, json, os, shutil
pcbnew.SwigPyIterator.next = pcbnew.SwigPyIterator.__next__
src = 'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/test_full_north.kicad_pcb'
pro_src = 'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_pro'
dru_src = 'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_dru'
name = 'test_p_1417_1452'
dst = f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_pcb'
drc_json = f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}_drc.json'
shutil.copy(pro_src, f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_pro')
shutil.copy(dru_src, f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_dru')
board = pcbnew.LoadBoard(src)
def p2v(x, y): return pcbnew.VECTOR2I(int(round(x * 1e6)), int(round(y * 1e6)))

for t in list(board.GetTracks()):
    if not isinstance(t, pcbnew.PCB_VIA):
        if t.GetNetname() == '3V3' and t.GetLayer() == pcbnew.F_Cu:
            p1, p2 = t.GetStart(), t.GetEnd()
            if abs(p1.x/1e6 - 14.3625) < 0.05 or abs(p2.x/1e6 - 14.3625) < 0.05:
                board.Remove(t)

pts_a = [(13.5125, 1.630), (14.175, 1.630), (14.175, 2.630), (13.5125, 2.630)]
for i in range(len(pts_a)-1):
    t = pcbnew.PCB_TRACK(board)
    t.SetStart(p2v(pts_a[i][0], pts_a[i][1])); t.SetEnd(p2v(pts_a[i+1][0], pts_a[i+1][1]))
    t.SetWidth(int(round(0.15 * 1e6))); t.SetLayer(pcbnew.F_Cu); t.SetNet(board.FindNet('SYS_RAW'))
    board.Add(t)

pts_b = [(13.5125, 0.630), (14.525, 0.630), (14.525, 4.100), (15.250, 4.100)]
for i in range(len(pts_b)-1):
    t = pcbnew.PCB_TRACK(board)
    t.SetStart(p2v(pts_b[i][0], pts_b[i][1])); t.SetEnd(p2v(pts_b[i+1][0], pts_b[i+1][1]))
    t.SetWidth(int(round(0.15 * 1e6))); t.SetLayer(pcbnew.F_Cu); t.SetNet(board.FindNet('3V3'))
    board.Add(t)

pcbnew.ZONE_FILLER(board).Fill(board.Zones())
board.Save(dst)
subprocess.run(['kicad-cli', 'pcb', 'drc', '--format', 'json', '-o', drc_json, dst], capture_output=True, text=True)
with open(drc_json) as f: d = json.load(f)
viols = []
for v in d.get('violations', []):
    t = v.get('type')
    items = [it.get('description', '') for it in v.get('items', [])]
    if 'Pad 11' in str(items) and 'U4001' in str(items) and not any('Track' in s for s in items): continue
    if 'Pad 3 of U4002' in str(items) or 'Pad 4 of U4002' in str(items) or 'Pad MP' in str(items): continue
    if t in ['clearance', 'shorting_items', 'hole_clearance', 'copper_edge_clearance', 'via_dangling', 'track_dangling', 'track_width']:
        viols.append((t, v.get('description'), items))
print(f'Violations count: {len(viols)}')
for v in viols: print(' ', v)
