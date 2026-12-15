"""Offline verification of saved v0.4.0 samples. Run python bench/verify_memory.py [root].

The CSV records counts and the live comparison flags, not the returned paths.
Rerun memory_speed.py to repeat the actual row-by-row comparisons.
"""
import argparse
import csv
import itertools
import json
import math
from pathlib import Path
from statistics import median


ENGINES = ("old", "new", "everything")
ORDERS = ["/".join(order) for order in itertools.permutations(ENGINES)]
MIB = 1024 ** 2


def check(condition, message):
    if not condition:
        raise ValueError(message)


def read_csv(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.DictReader(stream))


def times(values):
    values = sorted(values)
    return median(values), values[math.ceil(len(values) * 0.95) - 1]


def check_stats(rows, expected, label):
    check(len(rows) == expected["n"] == expected["matched"] > 0, f"{label}: sample count")
    for engine in ENGINES:
        p50, p95 = times(int(r[engine + "_ns"]) for r in rows)
        check((p50 / 1e6, p95 / 1e6) == (expected[engine + "_p50_ms"], expected[engine + "_p95_ms"]),
              f"{label}: {engine} percentiles")


def check_queries(rows, report):
    n = report["cases"]
    passes = {"cold": 1, "warmup": report["warmup"], "warm": report["rounds"]}
    check(n * sum(passes.values()) == len(rows) == report["attempts"] == report["matched"], "Missing queries")
    hits = {}
    for row in [report["empty"], *rows]:
        total = int(row["everything_total"])
        query = row.get("query", "")
        check(0 <= total <= report["records"] and total == hits.setdefault(query, total), f"{query}: hits")
        check(int(row["match"]) == 1, f"{query}: failed comparison")
        for engine in ENGINES:
            check(int(row[engine + "_match"]) == 1 and int(row[engine + "_total"]) == total,
                  f"{query}: {engine} mismatch")
            check(0 < int(row[engine + "_ns"]) <= int(row[engine + "_parsed_ns"]), f"{query}: invalid timer")
    check(hits[""] == report["records"], "Empty query count")
    cases = report["cold"]["queries"]
    check(len(cases) == n, "Missing cases")
    for phase, rounds in passes.items():
        subset = [r for r in rows if r["phase"] == phase]
        for turn in range(1, rounds + 1):
            batch = [r for r in subset if int(r["round"]) == turn]
            check(sorted(int(r["case"]) for r in batch) == list(range(n)), f"{phase} {turn}: cases")
            for pos, r in enumerate(batch, 1):
                i = int(r["case"])
                case = cases[i]
                check((r["query"], r["group"]) == (case["query"], case["group"]), f"Case {i}: query")
                check(int(r["pos"]) == pos and r["sequence"] == ORDERS[(i + turn - 1) % len(ORDERS)],
                      f"{phase} {turn}: order at {pos}")
        if phase == "warmup":
            continue
        data = report[phase]
        check_stats(subset, data["all"], phase)
        check(set(data["groups"]) == {r["group"] for r in subset}, f"{phase}: groups")
        for name, stats in data["groups"].items():
            check_stats([r for r in subset if r["group"] == name], stats, name)
        check(len(data["queries"]) == n, f"{phase}: queries")
        for i, case in enumerate(data["queries"]):
            check((case["case"], case["group"], case["query"]) == (i, cases[i]["group"], cases[i]["query"]),
                  f"{phase}: case {i}")
            check_stats([r for r in subset if int(r["case"]) == i], case, case["query"])
    return [r for r in rows if r["phase"] == "cold"]


def check_memory(rows, report):
    n = report["memory_samples"]
    phases = ("loaded", "cold", "warm")
    check(len(rows) == len(phases) * len(ENGINES) * n, "Missing memory samples")
    warm = {}
    for phase in phases:
        for engine in ENGINES:
            batch = [r for r in rows if r["phase"] == phase and r["engine"] == engine]
            check([int(r["sample"]) for r in batch] == list(range(1, n + 1)), f"{phase}: {engine} samples")
            for key in ("private_ws", "total_ws", "private_commit", "peak_total_ws"):
                aggregate = max if key == "peak_total_ws" else median
                value = aggregate(int(r[key]) for r in batch) / MIB
                check(round(value, 3) == report["memory_mib"][phase][engine][key], f"{phase}: {engine} {key}")
                if phase == "warm" and key == "total_ws":
                    warm[engine] = value
    return warm


def check_desktop(path, engine, report, cases):
    data = json.loads(path.read_text(encoding="utf-8"))
    check(data["version"] == report["versions"][engine] and data["sha256"] == report["sha256"]
          and data["records"] == report["records"], f"{path}: dataset or version")
    rows = data["rows"]
    check(len(rows) == data["attempts"] == len(cases) * data["rounds"], f"{path}: sample count")
    for i, row in enumerate(rows):
        turn, index = divmod(i, len(cases))
        case = cases[index]
        check((row["round"], row["index"], row["query"], row["hits"]) ==
              (turn + 1, index, case["query"], int(case["everything_total"])), f"{path}: row {i}")
    p50, p95 = times(r["ms"] for r in rows)
    check((p50, p95) == (data["p50"], data["p95"]), f"{path}: percentiles")
    mem = data["memory"]
    check(len(mem["samples_bytes"]) == report["memory_samples"], f"{path}: memory samples")
    medians = {key: round(median(s[key] for s in mem["samples_bytes"]) / MIB, 3)
               for key in ("main_private", "main_total", "group_private")}
    check(medians == mem["median_mib"], f"{path}: working sets")
    print(f"  Desktop {engine}: {len(rows)} queries, P50/P95 {p50}/{p95} ms, "
          f"group private {medians['group_private']:.3f} MiB")


def verify(folder):
    report = json.loads((folder / "summary.json").read_text(encoding="utf-8"))
    rows = read_csv(folder / "samples.csv")
    cases = check_queries(rows, report)
    ws = check_memory(read_csv(folder / "memory.csv"), report)
    print(f"{report['records']:,} entries, {len(rows)} comparisons verified. Warm results")
    for engine in ENGINES:
        p50, p95 = times(int(r[engine + "_ns"]) for r in rows if r["phase"] == "warm")
        print(f"  {engine}: P50/P95 {p50 / 1e6:.5f}/{p95 / 1e6:.5f} ms, total WS {ws[engine]:.3f} MiB")
    warm = [r for r in rows if r["phase"] == "warm"]
    faster = sum(int(r["new_ns"]) < int(r["everything_ns"]) for r in warm)
    sub_ms = sum(int(r["new_ns"]) < 1_000_000 for r in warm)
    print(f"  Focus: {faster}/{len(warm)} lower latency, {sub_ms}/{len(warm)} under 1 ms")
    stats = report["warm"]["all"]
    for key in ("p50_ms", "p95_ms"):
        reduction = 1 - stats["new_" + key] / stats["everything_" + key]
        print(f"  Focus vs Everything: {reduction:.2%} lower {key[:3].upper()}")
    print(f"  Focus vs Everything: {1 - ws['new'] / ws['everything']:.1%} lower total WS "
          f"({ws['everything'] - ws['new']:.2f} MiB saved)")
    if folder.name == "4m":
        for engine in ("old", "new"):
            check_desktop(folder / f"desktop-{engine}.json", engine, report, cases)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs="?", type=Path, default=Path(__file__).parent / "results" / "v0.4.0")
    root = parser.parse_args().root
    for name in ("1m", "4m"):
        verify(root / name)
