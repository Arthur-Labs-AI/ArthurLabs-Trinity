"""Exercise the flashed USB diagnostic; save raw evidence locally (not ADC proof)."""
import argparse
import json
import time
from datetime import datetime, timezone
from pathlib import Path

import serial

parser = argparse.ArgumentParser()
parser.add_argument("--port", default="/dev/cu.usbmodem101")
args = parser.parse_args()
evidence = {"timestamp_utc": datetime.now(timezone.utc).isoformat(), "port": args.port,
            "real_adc_tested": False, "messages": [], "checks": {}}
directory = Path(__file__).parent / "local"
directory.mkdir(exist_ok=True)


def collect_until(port, command, kind, timeout=6):
    port.write((command + "\n").encode())
    port.flush()
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        raw = port.readline().decode("utf-8", "replace").strip()
        if not raw:
            continue
        try:
            item = json.loads(raw)
        except json.JSONDecodeError:
            evidence["messages"].append({"raw": raw})
            continue
        evidence["messages"].append(item)
        if item.get("type") == kind:
            return item
    raise TimeoutError(f"No {kind} response after {command!r}")


try:
    with serial.Serial(args.port, 115200, timeout=0.25, dsrdtr=False, rtscts=False) as port:
        time.sleep(1)
        port.reset_input_buffer()
        status = collect_until(port, "status", "status")
        selftest = collect_until(port, "selftest", "selftest")
        blocked = collect_until(port, "adc-test", "adc_test")
        result = collect_until(port, "sim", "sim_done", 8)
        final_status = collect_until(port, "status", "status")
        samples = [m for m in evidence["messages"] if m.get("type") == "sample"]
        evidence["checks"] = {
            "correct_firmware": status.get("firmware") == "revb-usb-diag-0.1.0",
            "usb_sense_high": status.get("usb_present_gpio") == 1,
            "flash_8mb": status.get("flash_bytes") == 8388608,
            # Arduino getPsramSize() returns heap bytes after allocator overhead,
            # not the nominal silicon capacity reported by the ROM loader.
            "psram_heap_near_8mb": 8388608 - 65536 <= status.get("psram_bytes", 0) <= 8388608,
            "signed24": selftest.get("signed24") is True,
            "crc_known_vector": selftest.get("crc_known_vector") is True,
            "valid_frame": selftest.get("valid_frame") is True,
            "corrupt_frame_rejected": selftest.get("corrupt_frame_rejected") is True,
            "psram_read_write": selftest.get("psram_16k") is True,
            "real_adc_correctly_blocked": blocked.get("result") == "BLOCKED",
            "afe_request_off": status.get("afe_request") is False and final_status.get("afe_request") is False,
            "sim_1000_frames": result.get("frames") == 1000,
            "sim_zero_crc_errors": result.get("crc_errors") == 0,
            "sim_display_indices": [m["index"] for m in samples] == list(range(0, 1000, 25)),
            "sim_signed24_range": len(samples) == 40 and all(
                len(m.get("counts", [])) == 4 and all(-8388608 <= v <= 8388607 for v in m["counts"])
                for m in samples),
            "sim_all_channels_bipolar": all(v < 0 for v in result.get("min", [])) and
                                        all(v > 0 for v in result.get("max", [])) and
                                        len(result.get("min", [])) == len(result.get("max", [])) == 4,
            "no_reset_during_test": final_status.get("uptime_ms", 0) > status.get("uptime_ms", 0),
            "sim_labelled": result.get("source") == "SIMULATED" and result.get("real_adc_tested") is False,
        }
        print(json.dumps({"status": status, "selftest": selftest, "simulation": result,
                          "checks": evidence["checks"]}, indent=2))
        if not all(evidence["checks"].values()):
            raise RuntimeError("One or more checks failed; inspect local/verification.json")
except Exception as error:
    evidence["error"] = str(error)
    raise
finally:
    (directory / "verification.json").write_text(json.dumps(evidence, indent=2) + "\n")
