"""Compare two Focus engines and an isolated Everything instance on one EFU.

Run on Windows x64 with 64-bit Python:
  python bench/memory_speed.py --old old/focus-query.exe --new dist/focus-query.exe \
    --everything Everything.exe --efu bench-local/million.efu --out bench-local/run --rounds 12

The first pass measures early queries, not disk-cold behavior. All three
processes build fresh indexes after the EFU has been read for its checksum.
"""
import argparse
import contextlib
import csv
import ctypes as ct
from ctypes import wintypes as win
import datetime
import hashlib
import itertools
import json
import math
from pathlib import Path
import platform
import random
import statistics
import time

from compare import Focus, LIMIT, SEED, cpu
from corpus import GROUPS
from evbench import Everything


ENGINES = ("old", "new", "everything")
ORDERS = tuple(itertools.permutations(ENGINES))
MIB = 1024 ** 2
SAMPLES = 7
INTERVAL = .25


class Counters(ct.Structure):
    """Windows PROCESS_MEMORY_COUNTERS_EX2 (private WS requires a recent OS)."""
    _fields_ = [("cb", win.DWORD), ("PageFaultCount", win.DWORD)] + [
        (name, ct.c_size_t) for name in (
            "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage",
            "PagefileUsage", "PeakPagefileUsage", "PrivateUsage",
            "PrivateWorkingSetSize", "SharedCommitUsage"
        )
    ]


kernel = ct.WinDLL("kernel32", use_last_error=True)
kernel.OpenProcess.argtypes = [win.DWORD, win.BOOL, win.DWORD]
kernel.OpenProcess.restype = win.HANDLE
kernel.CloseHandle.argtypes = [win.HANDLE]
kernel.K32GetProcessMemoryInfo.argtypes = [win.HANDLE, ct.POINTER(Counters), win.DWORD]
kernel.K32GetProcessMemoryInfo.restype = win.BOOL


def process_bytes(pid):
    handle = kernel.OpenProcess(0x0410, False, pid)  # QUERY_INFORMATION | VM_READ
    if not handle:
        raise ct.WinError(ct.get_last_error())
    try:
        data = Counters()
        data.cb = ct.sizeof(data)
        if not kernel.K32GetProcessMemoryInfo(handle, ct.byref(data), data.cb):
            # Older systems can read EX but do not expose the private working set.
            data.cb = Counters.PrivateWorkingSetSize.offset
            if not kernel.K32GetProcessMemoryInfo(handle, ct.byref(data), data.cb):
                raise ct.WinError(ct.get_last_error())
        private = data.PrivateWorkingSetSize
        return dict(private_ws=private if 0 < private <= data.WorkingSetSize else None,
                    total_ws=data.WorkingSetSize, private_commit=data.PrivateUsage,
                    peak_total_ws=data.PeakWorkingSetSize)
    finally:
        kernel.CloseHandle(handle)


def sample_memory(servers, phase, raw):
    """Sample all processes together without pausing or trimming their working sets."""
    samples = {name: [] for name in ENGINES}
    for i in range(SAMPLES):
        if i:
            time.sleep(INTERVAL)
        for name, server in servers.items():
            values = process_bytes(server.pid)
            samples[name].append(values)
            raw.append(dict(phase=phase, sample=i + 1, engine=name, **values))
    result = {}
    for name, rows in samples.items():
        result[name] = {}
        for field in rows[0]:
            values = [row[field] for row in rows]
            statistic = max if field == "peak_total_ws" else statistics.median
            result[name][field] = None if None in values else round(statistic(values) / MIB, 3)
    print(phase, "MiB", result, flush=True)
    return result


def file_hash(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def stats(rows):
    result = {"n": len(rows), "matched": sum(row["match"] for row in rows)}
    for name in ENGINES:
        times = sorted(row[name + "_ns"] for row in rows)
        result[name + "_p50_ms"] = statistics.median(times) / 1e6
        result[name + "_p95_ms"] = times[math.ceil(.95 * len(times)) - 1] / 1e6
    return result


def request(servers, order, query):
    replies = {}
    for name in order:
        server = servers[name]
        if name == "everything":
            replies[name] = server.query(query, sort="time", limit=LIMIT, files_only=False)
        else:
            replies[name] = server.query(query)
    ref = replies["everything"]
    row = {"sequence": "/".join(order)}
    for name in ENGINES:
        reply = replies[name]
        for key in ("total", "ns", "parsed_ns"):
            row[f"{name}_{key}"] = reply[key]
        row[f"{name}_match"] = int(
            reply["total"] == ref["total"] and reply["rows"] == ref["rows"]
            and len(reply["rows"]) == min(LIMIT, reply["total"])
        )
    row["match"] = int(all(row[name + "_match"] for name in ENGINES))
    return row


def write_csv(path, rows):
    with path.open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def run(args):
    groups = GROUPS
    if args.software:
        from software import GROUPS as groups
    cases = [(group, q) for group, terms in groups.items() for q in terms]
    path = args.efu.resolve(strict=True)
    executables = {key: getattr(args, key).resolve(strict=True) for key in ENGINES}
    args.out.mkdir(parents=True, exist_ok=True)
    report = dict(
        date=datetime.date.today().isoformat(), cpu=cpu(), os=platform.platform(),
        sha256=file_hash(path), exe_sha256={k: file_hash(v) for k, v in executables.items()},
        seed=SEED, cases=len(cases), rounds=args.rounds, warmup=args.warmup, limit=LIMIT,
        launch_order=args.launch_order, memory_samples=SAMPLES, interval_s=INTERVAL,
        memory_mib={}, notes=[
            "Windows x64. Same EFU, separate processes, no existing database. EFU read for SHA-256 first.",
            "Focus CLI uses JSON pipes. Everything uses QUERY2W with fast date-modified sort. No GUI.",
            "Case-insensitive names sorted by modification time descending. No path, regex or pinyin.",
            "Cold is the first shuffled pass after one empty query. Warm excludes cold and warmup.",
            "For each engine the timer spans dispatch to full reply, excluding Python decoding.",
            "P50 is the median, P95 is nearest rank. All counts and first 160 rows are compared.",
            "Private WS and total WS are distinct. Total includes resident mapped and shared pages.",
            "Memory is the median of samples in MiB, except process-lifetime peak WS. Raw CSV uses bytes.",
            "Unsupported private WS counters are null. No working set trimming."
        ])
    rows, raw = [], []
    rng = random.Random(SEED)
    with contextlib.ExitStack() as stack:
        servers = {}
        for name in args.launch_order:
            app = (Everything(path, exe=executables[name], timeout=300) if name == "everything"
                   else Focus(path, executables[name]))
            servers[name] = stack.enter_context(app)
            print(name, "startup ms", round(app.startup_ns / 1e6, 2), flush=True)
        ev = servers["everything"]
        if not (ev.fast_date_modified_sort and ev.index_size and ev.index_date_modified):
            raise RuntimeError("Everything fast sort or indexed properties unavailable")
        report["versions"] = {k: v.version if k == "everything" else v.info["version"]
                              for k, v in servers.items()}
        report["index_ms"] = {k: v.startup_ns / 1e6 for k, v in servers.items()}
        report["index_bytes"] = {k: servers[k].info.get("index_bytes") for k in ("old", "new")}
        memory = report["memory_mib"]
        memory["loaded"] = sample_memory(servers, "loaded", raw)
        empty = request(servers, ENGINES, "")
        report["records"] = empty["everything_total"]
        report["empty"] = empty
        if not empty["match"] or any(servers[k].info["records"] != report["records"]
                                    for k in ("old", "new")):
            raise RuntimeError(f"Initial counts or empty pages differ: {empty}")
        print(report["versions"], report["records"], "records", flush=True)
        # Shuffle the sequence once per pass. Rotate each case through all six
        # engine permutations to distribute first/last position across rounds.
        phases = [("cold", 1), ("warmup", args.warmup), ("warm", args.rounds)]
        for phase, rounds in phases:
            for r in range(rounds):
                indices = list(range(len(cases)))
                rng.shuffle(indices)
                for pos, i in enumerate(indices):
                    group, text = cases[i]
                    order = ORDERS[(i + r) % len(ORDERS)]
                    row = dict(phase=phase, round=r + 1, pos=pos + 1, case=i, group=group, query=text,
                               **request(servers, order, text))
                    rows.append(row)
                    if not row["match"]:
                        print("Mismatch", row, flush=True)
                print(phase, r + 1, "/", rounds, stats(rows[-len(cases):]), flush=True)
            if phase != "warmup":
                memory[phase] = sample_memory(servers, phase, raw)

    report["attempts"] = len(rows)
    report["matched"] = sum(r["match"] for r in rows)
    for phase in ("cold", "warm"):
        subset = [r for r in rows if r["phase"] == phase]
        group_stats = {group: stats([r for r in subset if r["group"] == group]) for group in groups}
        per_case = [dict(case=i, group=g, query=q, **stats([r for r in subset if r["case"] == i]))
                    for i, (g, q) in enumerate(cases)]
        report[phase] = dict(all=stats(subset), groups=group_stats, queries=per_case)
        print(phase, report[phase]["all"], flush=True)
    write_csv(args.out / "samples.csv", rows)
    write_csv(args.out / "memory.csv", raw)
    (args.out / "summary.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n",
                                           encoding="utf-8")
    print("Matched", report["matched"], "of", len(rows), flush=True)
    if report["matched"] != len(rows):
        raise SystemExit("Mismatched results, see samples.csv")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("old", "new", "everything", "efu", "out"):
        parser.add_argument("--" + option, type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=12, help="Measured warm passes")
    parser.add_argument("--warmup", type=int, default=1, help="Extra passes after the first (cold) pass")
    parser.add_argument("--software", action="store_true", help="Use the Windows component query set")
    parser.add_argument("--launch-order", nargs=3, choices=ENGINES, default=list(ENGINES))
    options = parser.parse_args()
    if options.rounds < 1 or options.warmup < 0 or set(options.launch_order) != set(ENGINES):
        parser.error("Use positive rounds, nonnegative warmup and all three engines once")
    if ct.sizeof(ct.c_size_t) != 8:
        parser.error("Use 64-bit Python for x64 process counters")
    run(options)
