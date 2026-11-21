#!/usr/bin/env python3
"""Prepare, authorize once, or recover the isolated P6-B diagnostic."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
from contextlib import closing
import sqlite3
import stat
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ENTRY = "providers::graph_smoke::quality::reliability::graph_p6b::p6b_entrypoint"
CONTRACT_SHA256 = "9c183b3303fddc7a0177183c678037dab1f7892f64273adafa0087fb3e41a2db"
APPROVAL = "approve-one-p6b-diagnostic"
MANIFEST_FIELDS = {"schema_version", "sha256", "case_count",
                   "language_distribution", "qualification_criteria"}
U64_MAX = 2**64 - 1
WHITE_SPACE = "\t\n\v\f\r \u0085\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            sha.update(chunk)
    return sha.hexdigest()


def unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON field")
        result[key] = value
    return result


def invalid_number(_):
    raise ValueError("invalid JSON number")


def public_manifest(path):
    def unsigned(token):
        require(token.isascii() and token.isdigit() and int(token) <= U64_MAX,
                "invalid unsigned manifest integer")
        return int(token)

    raw = path.read_bytes()
    data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique, parse_int=unsigned,
                      parse_float=invalid_number, parse_constant=invalid_number)
    require(isinstance(data, dict) and data.keys() == MANIFEST_FIELDS,
            "invalid five-field public manifest")
    distribution = data["language_distribution"]
    criteria = data["qualification_criteria"]
    require(data["schema_version"] == "arthur.p6b.holdout.1"
            and isinstance(data["sha256"], str)
            and re.fullmatch(r"[0-9a-f]{64}", data["sha256"])
            and isinstance(distribution, dict)
            and distribution.keys() == {"bulgarian", "english", "mixed"}
            and all(type(n) is int and n > 0 for n in distribution.values())
            and type(data["case_count"]) is int
            and sum(distribution.values()) == data["case_count"]
            and isinstance(criteria, list) and criteria
            and all(isinstance(item, str) and item.strip(WHITE_SPACE)
                    and not any(0xd800 <= ord(c) <= 0xdfff for c in item) for item in criteria),
            "invalid public manifest values")
    return data, hashlib.sha256(raw).hexdigest()


def private_directory(path):
    info = path.lstat()
    require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.getuid()
            and not info.st_mode & 0o077, "expected an owner-only directory")
    return path


def sync_directory(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def durable_new(path, data):
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "wb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    sync_directory(path.parent)


def publish(path, value):
    # A reader sees a complete report or an absent report after a crash.
    fd, pending = tempfile.mkstemp(prefix=path.name + ".", suffix=".pending", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as file:
            file.write(encode(value))
            file.flush()
            os.fsync(file.fileno())
        os.link(pending, path)
        sync_directory(path.parent)
    finally:
        os.unlink(pending)


def encode(value):
    return (json.dumps(value, ensure_ascii=False, sort_keys=True) + "\n").encode("utf-8")


def content(path):
    return json.loads(path.read_bytes())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def clean_commit():
    require(not git("status", "--porcelain", "--untracked-files=all"),
            "prepare or run from a clean candidate checkout")
    return git("rev-parse", "HEAD")


def build():
    env = os.environ.copy()
    # The build and input preflight do not use provider credentials.
    for key in ["OPENAI_API_KEY", "DREX_API_KEY"]:
        env.pop(key, None)
    # Do not let user-specific compiler settings reuse or substitute the candidate.
    for key in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
                "RUSTC_WORKSPACE_WRAPPER", "RUSTC", "CARGO_BUILD_RUSTC"]:
        env.pop(key, None)
    command = ["cargo", "test", "--locked", "--offline", "--manifest-path",
               "apps/arthur/src-tauri/Cargo.toml", "--lib", "--no-run", "--message-format=json"]
    process = subprocess.run(command, cwd=ROOT, env=env, text=True, stdout=subprocess.PIPE,
                             check=True)
    artifacts = []
    for line in process.stdout.splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-message":
            sys.stderr.write(event["message"].get("rendered") or "")
        if (event["reason"] == "compiler-artifact" and event.get("executable")
                and event["target"]["name"] == "arthur_lib" and event["profile"]["test"]):
            artifacts.append(event["executable"])
    require(len(artifacts) == 1, "could not identify the native diagnostic executable")
    return Path(artifacts[0]).resolve()


def invoke(binary, output, mode, *, keys=None, lock=None):
    env = os.environ.copy()
    for name in ["OPENAI_API_KEY", "DREX_API_KEY", "ARTHUR_P6B_APPROVAL"]:
        env.pop(name, None)
    env.update(ARTHUR_P6B_DIRECTORY=str(output), ARTHUR_P6B_MODE=mode)
    if keys:
        env.update(keys, ARTHUR_P6B_APPROVAL=APPROVAL)
    return subprocess.run([str(binary), "--ignored", "--exact", "--nocapture", ENTRY],
                          cwd=ROOT, env=env, pass_fds=() if lock is None else (lock,)).returncode


def require_blind_fields(raw):
    # Reject accidental export of reference material before writing the input
    # into candidate custody. The native parser enforces the full contract.
    data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique,
                      parse_constant=invalid_number)
    require(isinstance(data, dict) and data.keys() == {"schema_version", "objects", "cases"}
            and data["schema_version"] == "arthur.p6b.runner-input.1",
            "input must be the blind source export")
    fields = {
        "objects": {"source_id", "project_id", "object_id", "revision_id", "title", "body"},
        "cases": {"case_id", "a_source_id", "b_source_id"},
    }
    for section, permitted in fields.items():
        require(isinstance(data[section], list)
                and all(isinstance(row, dict) and row.keys() == permitted
                        and all(isinstance(value, str) for value in row.values())
                        for row in data[section]),
                "input must contain only raw source fields and pair identifiers")


def prepare(args):
    commit = clean_commit()
    manifest, manifest_hash = public_manifest(args.manifest)
    binary = build()
    require(clean_commit() == commit, "candidate checkout changed during build")
    with args.input.open("rb") as source:
        raw = source.read(16 * 1024 * 1024 + 1)
    require(len(raw) <= 16 * 1024 * 1024, "input exceeds the runner byte limit")
    require_blind_fields(raw)
    output = args.output.absolute()
    output.mkdir(mode=0o700)
    sync_directory(output.parent)
    durable_new(output / "input.json", raw)
    if args.calibration:
        with args.calibration.open("rb") as file:
            receipt = file.read(64 * 1024 + 1)
        require(len(receipt) <= 64 * 1024, "calibration receipt exceeds size limit")
        durable_new(output / "calibration.json", receipt)
    require(invoke(binary, output, "prepare") == 0 and (output / "plan.json").is_file(),
            "native input validation failed")
    plan = content(output / "plan.json")
    require(len(plan["case_ids"]) == manifest["case_count"], "public case count mismatch")
    record = {"schema_version": "arthur.p6b.freeze.1", "candidate_commit": commit,
              "public_contract_archive_sha256": CONTRACT_SHA256,
              "public_manifest_sha256": manifest_hash, "package_sha256": manifest["sha256"],
              "input_sha256": digest(output / "input.json"),
              "calibration_sha256": digest(output / "calibration.json") if args.calibration else None,
              "binary": str(binary),
              "binary_sha256": digest(binary), "plan": plan,
              "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()}
    publish(output / "freeze.json", record)
    print(json.dumps({"freeze_sha256": digest(output / "freeze.json"), **record}, indent=2))


def log_records(path):
    if not path.exists():
        return [], False
    raw = path.read_bytes().split(b"\n")
    # Only terminated records are durable for recovery. Preserve a torn tail verbatim.
    return [json.loads(line) for line in raw[:-1]], bool(raw[-1])


def recover_native(path):
    if not path.exists():
        return None
    queries = {
        "claim_projections": "SELECT payload FROM cg2_claim_projections ORDER BY object_id",
        "observations": "SELECT payload FROM cg2_semantic_observations ORDER BY candidate_id",
        "relation_heads": "SELECT payload FROM cg2_claim_relations ORDER BY id",
    }
    try:
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            state = {table: [json.loads(row[0]) for row in db.execute(sql)]
                     for table, sql in queries.items()}
            state["semantic_requests"] = [
                {"attempt": row[0], "stage": row[1], "state": row[2],
                 "reserved_microusd": row[3],
                 "accounting": json.loads(row[4]) if row[4] is not None else None}
                for row in db.execute(
                    "SELECT id,stage,state,reservation,accounting FROM cg2_semantic_requests ORDER BY id")]
            state["verification_attempts"] = [
                {"attempt": row[0], "candidate_id": row[1], "state": row[2],
                 "accounting": json.loads(row[3]) if row[3] is not None else None}
                for row in db.execute(
                    "SELECT id,candidate_id,state,accounting FROM cg2_verification_attempts ORDER BY id")]
            return state
    except (sqlite3.Error, ValueError):
        return {"read_error": "native_state_unavailable"}


def accounting(folder):
    entries, spend_torn = log_records(folder / "spend.jsonl")
    events, events_torn = log_records(folder / "events.jsonl")
    reserves, settled = {}, {}
    for entry in entries:
        state = entry["state"]
        if state == "reserved":
            reserves[entry["number"]] = entry
        elif state in {"reconciled", "uncertain", "overrun"}:
            settled[entry["number"]] = entry
    system_one = sum(row.get("stage") == "system_one" for row in reserves.values())
    counts = {"paid_requests_reserved": len(reserves),
              "generation_reservations": len(reserves) - system_one, "generation_dispatch_started": 0,
              "system_one_reservations": system_one, "system_one_dispatch_started": 0,
              "input_count_dispatch_started": 0, "reported_input_tokens": 0,
              "reported_output_tokens": 0, "reconciled_microusd": 0, "held_microusd": 0,
              "reported_overrun_microusd": 0}
    for event in events:
        if event["state"] == "dispatch_started":
            counts[event["operation"] + "_dispatch_started"] += 1
    for number, reservation in reserves.items():
        entry = settled.get(number, {})
        counts["reported_input_tokens"] += entry.get("input_tokens") or 0
        counts["reported_output_tokens"] += entry.get("output_tokens") or 0
        if entry.get("state") == "reconciled":
            counts["reconciled_microusd"] += entry["estimated_microusd"]
        else:
            counts["held_microusd"] += reservation["reserved_microusd"]
            if entry.get("state") == "overrun":
                counts["reported_overrun_microusd"] += entry["estimated_microusd"]
    return counts, spend_torn or events_torn


def summarize(output, freeze):
    cases, totals = [], {}
    for index, case_id in enumerate(freeze["plan"]["case_ids"]):
        folder = output / "cases" / f"{index:03}"
        counts, torn = accounting(folder)
        for key, value in counts.items():
            totals[key] = totals.get(key, 0) + value
        result = folder / "result.json"
        row = {"case_id": case_id, "accounting": counts, "torn_journal_tail": torn}
        if result.is_file():
            record = content(result)
            require(record["case"]["case_id"] == case_id, "case result identity mismatch")
            row.update(state="recorded", result=str(result.relative_to(output)),
                       pair_coverage=record["pair_coverage"], accounting_halt=record["accounting_halt"])
        elif folder.exists():
            row.update(state="interrupted", recovered_native_state=recover_native(folder / "graph.sqlite"))
        else:
            row.update(state="not_started")
        cases.append(row)
    complete = all(row["state"] == "recorded" and not row["torn_journal_tail"]
                   and not row["accounting_halt"] for row in cases)
    return {"schema_version": "arthur.p6b.cohort-result.1", "freeze": freeze,
            "state": "complete" if complete else "incomplete", "cases": cases,
            "provider_accounting": totals, "cost_basis": "configured_rates_not_invoice"}


def locked(output):
    fd = os.open(output / "freeze.json", os.O_RDONLY | os.O_NOFOLLOW)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        os.close(fd)
        raise ValueError("an execution or recovery is still active") from None
    return fd


def execute(args):
    require(args.approve == APPROVAL, "explicit authorization for one diagnostic required")
    output = private_directory(args.output.absolute())
    ledger = private_directory(args.ledger.absolute())
    lock = locked(output)
    try:
        freeze_path = output / "freeze.json"
        require(digest(freeze_path) == args.freeze_sha256, "freeze approval digest mismatch")
        freeze = content(freeze_path)
        require(clean_commit() == freeze["candidate_commit"], "candidate commit differs from freeze")
        require(freeze["public_contract_archive_sha256"] == CONTRACT_SHA256,
                "public contract differs from freeze")
        require(freeze["plan"]["routing_policy"]["calibration"] is not None,
                "P6-B requires validated Drex calibration")
        require(digest(output / "calibration.json") == freeze.get("calibration_sha256"),
                "Drex calibration bytes differ from freeze")
        require(len(freeze["plan"]["case_ids"]) == 80, "paid entry requires a frozen 80-case input")
        require(re.fullmatch(r"[0-9a-f]{64}", freeze["package_sha256"]), "invalid package digest")
        require(digest(output / "input.json") == freeze["input_sha256"], "raw input differs from freeze")
        binary = Path(freeze["binary"])
        require(digest(binary) == freeze["binary_sha256"], "executable differs from freeze")
        require(args.max_microusd >= freeze["plan"]["max_cost_microusd"],
                "authorization is below the frozen worst-case cost")
        keys = {name: os.environ.get(name, "").strip() for name in ("OPENAI_API_KEY", "DREX_API_KEY")}
        for name, key in keys.items():
            require(key and not any(c.isspace() for c in key), f"{name} required")
        require(not (output / "started.json").exists(), "this output was already consumed")
        # One shared custodian ledger across all revisions and output directories.
        marker = {"output": str(output), "freeze_sha256": args.freeze_sha256,
                  "approved_max_microusd": args.max_microusd}
        durable_new(ledger / (freeze["package_sha256"] + ".json"), encode(marker))
        durable_new(output / "started.json", encode(marker))
        rc = invoke(binary, output, "run", keys=keys, lock=lock)
        summary = summarize(output, freeze)
        if rc:
            summary.update(state="incomplete", native_exit_code=rc)
        publish(output / "summary.json", summary)
        return 0 if summary["state"] == "complete" else 1
    finally:
        os.close(lock)


def recover(args):
    output = private_directory(args.output.absolute())
    lock = locked(output)
    try:
        require((output / "started.json").is_file(), "execution was never opened")
        if (output / "summary.json").is_file():
            summary = content(output / "summary.json")
        elif (output / "recovery.json").is_file():
            summary = content(output / "recovery.json")
        else:
            summary = summarize(output, content(output / "freeze.json"))
            summary["state"] = "incomplete"
            publish(output / "recovery.json", summary)
        print(json.dumps({"state": summary["state"], "provider_accounting": summary["provider_accounting"]}))
    finally:
        os.close(lock)


def calibrate(args):
    # This mode executes a native replay only, with both credentials stripped.
    require(bool(args.validation) == bool(args.fit_report),
            "validation requires the previously frozen fit report")
    binary = build()
    output = args.output.absolute()
    output.mkdir(mode=0o700)
    for source, name in [(args.fit, "fit.json"), (args.validation, "validation.json"),
                         (args.fit_report, "fit-report.json"), (args.policy, "policy.json")]:
        if source:
            with source.open("rb") as file:
                raw = file.read(64 * 1024 * 1024 + 1)
            require(len(raw) <= 64 * 1024 * 1024, "development cohort exceeds 64 MiB")
            durable_new(output / name, raw)
    require(invoke(binary, output, "calibrate") == 0, "development calibration replay failed")
    report = content(output / "calibration-report.json")
    print(json.dumps(report, indent=2))
    return 0 if report["state"] in {"fit_only", "qualified"} else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    preflight = commands.add_parser("prepare")
    preflight.add_argument("--input", type=Path, required=True)
    preflight.add_argument("--manifest", type=Path, required=True)
    preflight.add_argument("--calibration", type=Path)
    calibration = commands.add_parser("calibrate")
    calibration.add_argument("--fit", type=Path, required=True)
    calibration.add_argument("--validation", type=Path)
    calibration.add_argument("--fit-report", type=Path)
    calibration.add_argument("--policy", type=Path, help="uncalibrated native policy (defaults to P6-B)")
    live = commands.add_parser("run")
    live.add_argument("--ledger", type=Path, required=True)
    live.add_argument("--approve", required=True)
    live.add_argument("--freeze-sha256", required=True)
    live.add_argument("--max-microusd", type=int, required=True)
    recovery = commands.add_parser("recover")
    for command in [preflight, live, recovery, calibration]:
        command.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        return {"prepare": prepare, "run": execute, "recover": recover, "calibrate": calibrate}[args.command](args)
    except (FileExistsError, ValueError, OSError, subprocess.SubprocessError) as error:
        # Never log credential content, provider bodies, or raw input values.
        print(f"P6-B: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
