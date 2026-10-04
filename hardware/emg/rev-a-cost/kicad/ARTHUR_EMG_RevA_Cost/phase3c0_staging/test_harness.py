
import pcbnew
import subprocess
import json
import os
import shutil

pcbnew.SwigPyIterator.next = pcbnew.SwigPyIterator.__next__

def run_test(tracks, vias, name="test_opt"):
    board_src = "hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_pcb"
    pro_src = "hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_pro"
    dru_src = "hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/ARTHUR_EMG_RevA_Cost.kicad_dru"
    
    board_dst = f"hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_pcb"
    pro_dst = f"hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_pro"
    dru_dst = f"hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}.kicad_dru"
    drc_json = f"hardware/emg/rev-a-cost/kicad/ARTHUR_EMG_RevA_Cost/{name}_drc.json"
    
    shutil.copy(pro_src, pro_dst)
    if os.path.exists(dru_src):
        shutil.copy(dru_src, dru_dst)
        
    board = pcbnew.LoadBoard(board_src)
    
    def p2v(x, y):
        return pcbnew.VECTOR2I(int(round(x * 1e6)), int(round(y * 1e6)))
        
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
        
    filler = pcbnew.ZONE_FILLER(board)
    filler.Fill(board.Zones())
    board.Save(board_dst)
    
    subprocess.run(["kicad-cli", "pcb", "drc", "--format", "json", "-o", drc_json, board_dst], capture_output=True, text=True)
    with open(drc_json) as f:
        d = json.load(f)
        
    viols = []
    for v in d.get("violations", []):
        t = v.get("type")
        if t in ["clearance", "shorting_items", "hole_clearance", "copper_edge_clearance", "via_dangling", "track_dangling"]:
            desc = v.get("description", "")
            items = [it.get("description", "") for it in v.get("items", [])]
            if "Pad 11" in str(items) and "U4001" in str(items):
                continue
            if t == "copper_edge_clearance":
                continue
            viols.append((t, desc, items))
    return len(viols), viols
