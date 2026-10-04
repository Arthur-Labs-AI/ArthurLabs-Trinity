# Phase 3A eastern composition repair — gate failed

No western bridges were routed. No EastClean checkpoint was created.
Recovered and Combined boards remain unchanged.

KiCad command: `kicad-cli pcb drc --severity-all --all-track-errors --refill-zones --format json`.

Recovered: 525 violations, 129 unconnected items.
Combined with all-track-errors: 558 violations, 129 unconnected items.
Delta: 5 crossings (CS_N 2, SCLK 2, MOSI 1), 2 MOSI clearances,
3 expected dangling warnings, 23 unrelated nonmirrored text warnings.

CS_N candidate 1: short F.Cu hop, two new vias. Failed: via clearances,
USB_VBUS pad shorts and hole clearance. Existing 14 vias preserved.
CS_N candidate 2: longer F.Cu alternative, one new via. Failed: multiple
component pad shorts and clearance. No candidate accepted or frozen.
Only two alternatives generated; neither is a usable checkpoint.

MOSI isolated local adjustment: shifted the diagonal +0.100 mm in X;
adjacent horizontal endpoints changed to maintain connection and 45 degrees.
Original eastern pad/via endpoint unchanged. This removes both D402-COM
clearance violations (corner geometric clearance approx. 0.2596 mm),
but its previously omitted crossing with U502D remains.
Local check board: phase3a_mosi_local_check.kicad_pcb; not frozen.

Text warning classification: latent on unchanged existing objects.
Combined was made by text insertion, not PCB serialization; recovered content
is preserved byte for byte. Project sidecars are identical, with no exclusions.
The exact reason KiCad emits those warnings only after additions is unresolved;
no text or silkscreen changes are warranted or made.

Frozen four-net routing, Phase 1, Phase 2, SCLK, existing vias, RF keepout,
and zone definitions were not edited in any repair candidate.

CS_N EASTERN SECTION: FAIL
SCLK EASTERN SECTION: FAIL — 2 existing copper crossings
MOSI EASTERN SECTION: FAIL — 1 existing copper crossing
EASTERN SUBSYSTEM COMPOSABLE: NO
READY FOR WESTERN BRIDGES: NO

Completion requires repair scope that addresses the SCLK and MOSI crossings,
in addition to a viable CS_N layer transition. A clearance-only MOSI adjustment
cannot meet the no-crossings gate. No clean board is mislabeled EastClean.
