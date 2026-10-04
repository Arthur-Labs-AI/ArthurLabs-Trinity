import pcbnew, subprocess, json, os, shutil
pcbnew.SwigPyIterator.next = pcbnew.SwigPyIterator.__next__

board_base = 'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_pcb'
pro_src = 'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_pro'
dru_src = 'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_dru'

def p2v(x, y): return pcbnew.VECTOR2I(int(round(x * 1e6)), int(round(y * 1e6)))

def test_routing(tracks, vias, name):
    dst = f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_pcb'
    drc_json = f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}_drc.json'
    shutil.copy(pro_src, f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_pro')
    shutil.copy(dru_src, f'hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_dru')
    board = pcbnew.LoadBoard(board_base)
    
    for pos, net, size, drill in vias:
        v = pcbnew.PCB_VIA(board)
        v.SetPosition(p2v(pos[0], pos[1]))
        v.SetWidth(int(round(size * 1e6)))
        v.SetDrill(int(round(drill * 1e6)))
        v.SetNet(board.FindNet(net))
        v.SetLayerPair(pcbnew.F_Cu, pcbnew.B_Cu)
        v.SetViaType(pcbnew.VIATYPE_THROUGH)
        board.Add(v)
        
    for p1, p2, net, width, layer in tracks:
        t = pcbnew.PCB_TRACK(board)
        t.SetStart(p2v(p1[0], p1[1]))
        t.SetEnd(p2v(p2[0], p2[1]))
        t.SetWidth(int(round(width * 1e6)))
        t.SetLayer(layer)
        t.SetNet(board.FindNet(net))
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
    return len(viols), viols

# Common power tracks (SW_L1, SW_L2, GND, AFE_3V0, 3V3 dist, SYS_RAW)
# We test a pair of X coordinates for (x_sys, x_3v3)
for x_sys, x_3v3 in [(14.175, 14.525), (14.200, 14.550), (14.150, 14.500)]:
    # Tracks:
    tracks = []
    vias = []
    
    # 1. GND Vias
    vias.append(((12.500, 1.350), 'GND', 0.50, 0.30))
    vias.append(((12.500, 1.950), 'GND', 0.50, 0.30))
    vias.append(((17.150, 4.100), 'GND', 0.50, 0.30)) # C4003.2
    vias.append(((23.750, 1.500), 'GND', 0.50, 0.30)) # C4004.2
    vias.append(((30.300, 1.150), 'GND', 0.50, 0.30)) # C4006.2
    vias.append(((29.690, 4.500), 'GND', 0.50, 0.30)) # C502.1
    vias.append(((28.150, 4.250), 'GND', 0.50, 0.30)) # C4005.2
    vias.append(((11.650, 4.200), 'GND', 0.50, 0.30)) # C4001.2
    vias.append(((9.700, 3.550), 'GND', 0.50, 0.30))  # C4002.2
    vias.append(((24.900, 1.550), 'GND', 0.50, 0.30)) # U4002.2
    
    # GND ties on F.Cu
    tracks.append(((11.488, 1.630), (12.000, 1.630), 'GND', 0.20, pcbnew.F_Cu)) # Pin 3
    tracks.append(((13.512, 1.130), (13.000, 1.130), 'GND', 0.20, pcbnew.F_Cu)) # Pin 9
    tracks.append(((13.512, 2.130), (13.000, 2.130), 'GND', 0.20, pcbnew.F_Cu)) # Pin 7
    tracks.append(((25.863, 1.550), (24.900, 1.550), 'GND', 0.25, pcbnew.F_Cu)) # U4002.2
    
    # 2. SW_L1
    vias.append(((10.000, 2.600), 'SW_L1', 0.50, 0.30))
    vias.append(((15.425, 1.620), 'SW_L1', 0.50, 0.30))
    tracks.append(((11.488, 2.130), (10.750, 2.130), 'SW_L1', 0.20, pcbnew.F_Cu))
    tracks.append(((10.750, 2.130), (10.750, 2.600), 'SW_L1', 0.20, pcbnew.F_Cu))
    tracks.append(((10.750, 2.600), (10.000, 2.600), 'SW_L1', 0.20, pcbnew.F_Cu))
    tracks.append(((10.000, 2.600), (15.425, 2.600), 'SW_L1', 0.20, pcbnew.B_Cu))
    tracks.append(((15.425, 2.600), (15.425, 1.620), 'SW_L1', 0.20, pcbnew.B_Cu))
    
    # 3. SW_L2
    vias.append(((7.500, 3.000), 'SW_L2', 0.50, 0.30))
    vias.append(((17.575, 1.620), 'SW_L2', 0.50, 0.30))
    tracks.append(((11.488, 1.130), (10.750, 1.130), 'SW_L2', 0.15, pcbnew.F_Cu))
    tracks.append(((10.750, 1.130), (10.750, 0.850), 'SW_L2', 0.15, pcbnew.F_Cu))
    tracks.append(((10.750, 0.850), (8.580, 0.850), 'SW_L2', 0.15, pcbnew.F_Cu))
    tracks.append(((8.580, 0.850), (8.580, 2.700), 'SW_L2', 0.15, pcbnew.F_Cu))
    tracks.append(((8.580, 2.700), (7.500, 3.000), 'SW_L2', 0.15, pcbnew.F_Cu))
    tracks.append(((7.500, 3.000), (7.500, 0.700), 'SW_L2', 0.20, pcbnew.B_Cu))
    tracks.append(((7.500, 0.700), (17.575, 0.700), 'SW_L2', 0.20, pcbnew.B_Cu))
    tracks.append(((17.575, 0.700), (17.575, 1.620), 'SW_L2', 0.20, pcbnew.B_Cu))
    
    # 4. SYS_RAW
    vias.append(((9.700, 1.650), 'SYS_RAW', 0.50, 0.30)) # C4002.1
    vias.append(((13.550, 4.200), 'SYS_RAW', 0.50, 0.30)) # C4001.1
    tracks.append(((11.488, 2.630), (11.488, 2.850), 'SYS_RAW', 0.25, pcbnew.F_Cu))
    tracks.append(((11.488, 2.850), (13.512, 2.850), 'SYS_RAW', 0.25, pcbnew.F_Cu))
    tracks.append(((13.512, 2.850), (13.512, 2.630), 'SYS_RAW', 0.25, pcbnew.F_Cu))
    tracks.append(((13.512, 2.850), (13.550, 4.200), 'SYS_RAW', 0.40, pcbnew.F_Cu))
    tracks.append(((9.700, 1.650), (8.400, 1.650), 'SYS_RAW', 0.20, pcbnew.B_Cu))
    tracks.append(((8.400, 1.650), (8.400, 4.800), 'SYS_RAW', 0.20, pcbnew.B_Cu))
    tracks.append(((8.400, 4.800), (13.550, 4.800), 'SYS_RAW', 0.20, pcbnew.B_Cu))
    tracks.append(((13.550, 4.800), (13.550, 4.200), 'SYS_RAW', 0.20, pcbnew.B_Cu))
    # Pin 8 to Pin 6 tie
    tracks.append(((13.5125, 1.630), (x_sys, 1.630), 'SYS_RAW', 0.15, pcbnew.F_Cu))
    tracks.append(((x_sys, 1.630), (x_sys, 2.630), 'SYS_RAW', 0.15, pcbnew.F_Cu))
    tracks.append(((x_sys, 2.630), (13.5125, 2.630), 'SYS_RAW', 0.15, pcbnew.F_Cu))
    
    # 5. 3V3
    vias.append(((15.250, 4.100), '3V3', 0.50, 0.30)) # C4003.1
    vias.append(((21.850, 1.500), '3V3', 0.50, 0.30)) # C4004.1
    # Pin 10 to C4003.1
    tracks.append(((13.5125, 0.630), (x_3v3, 0.630), '3V3', 0.15, pcbnew.F_Cu))
    tracks.append(((x_3v3, 0.630), (x_3v3, 4.100), '3V3', 0.15, pcbnew.F_Cu))
    tracks.append(((x_3v3, 4.100), (15.250, 4.100), '3V3', 0.15, pcbnew.F_Cu))
    # 3V3 distribution
    tracks.append(((15.250, 4.100), (15.250, 5.150), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((15.250, 5.150), (18.880, 5.150), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((18.880, 5.150), (18.880, 4.150), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((15.250, 4.100), (15.250, 3.500), '3V3', 0.30, pcbnew.B_Cu))
    tracks.append(((15.250, 3.500), (21.850, 3.500), '3V3', 0.30, pcbnew.B_Cu))
    tracks.append(((21.850, 3.500), (21.850, 1.500), '3V3', 0.30, pcbnew.B_Cu))
    tracks.append(((21.850, 1.500), (21.850, 2.600), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((21.850, 2.600), (25.863, 2.600), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((25.863, 2.600), (25.863, 2.500), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((25.863, 2.500), (26.250, 3.500), '3V3', 0.25, pcbnew.F_Cu))
    tracks.append(((26.250, 3.500), (26.250, 4.250), '3V3', 0.25, pcbnew.F_Cu))
    
    # 6. AFE_3V0
    tracks.append(((28.137, 2.500), (29.500, 2.500), 'AFE_3V0', 0.30, pcbnew.F_Cu))
    tracks.append(((29.500, 2.500), (29.500, 3.050), 'AFE_3V0', 0.30, pcbnew.F_Cu))
    tracks.append(((29.500, 3.050), (30.300, 3.050), 'AFE_3V0', 0.30, pcbnew.F_Cu))
    tracks.append(((30.300, 3.050), (30.710, 3.050), 'AFE_3V0', 0.30, pcbnew.F_Cu))
    tracks.append(((30.710, 3.050), (30.710, 4.500), 'AFE_3V0', 0.30, pcbnew.F_Cu))

    cnt, viols = test_routing(tracks, vias, f'test_{int(x_sys*1000)}_{int(x_3v3*1000)}')
    print(f'Results for x_sys={x_sys}, x_3v3={x_3v3}: viols={cnt}')
    for v in viols:
        print('  ', v[0], v[1], v[2])
