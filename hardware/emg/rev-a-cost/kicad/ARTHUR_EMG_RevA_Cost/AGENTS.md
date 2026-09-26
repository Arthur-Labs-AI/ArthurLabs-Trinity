# KiCad routing continuation constraints

Routing Phase 3A is permanently FROZEN and accepted by the user.
Read [PHASE3A_ROUTING_FREEZE.md](PHASE3A_ROUTING_FREEZE.md) and use
`ARTHUR_EMG_RevA_Cost_Phase3A_ThreeNetClean.kicad_pcb` as the authoritative
routing continuation checkpoint. Do not use the failed Combined experiment
or the earlier Recovered state as a continuation base.

Preserve AFE_CLKIN, MCU_SCLK, MCU_MOSI, AFE_MISO, MCU_CS_N, AFE_DRDY_N,
MCU_RESET_N_AFE; all 14 Phase 3A vias; all Phase 3A F.Cu/B.Cu geometry;
Phase 1 analog; Phase 2 power; placement; RF keepout; and In1/In2 GND structure.
Modify frozen geometry only if later full-board verification proves a concrete
electrical or manufacturing blocker. Preserve and document that evidence and
the minimum necessary change. Do not reroute frozen nets for optimization.

Preserve the four accepted evidence files named in PHASE3A_ROUTING_FREEZE.md.
Use real KiCad DRC with `--all-track-errors` and zone refill for later routing
validation. Compare copper violation identities/categories against the accepted
baseline separately from latent text warnings and pre-existing violations.
