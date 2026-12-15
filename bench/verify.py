"""Recalculate every displayed latency statistic using only saved samples."""
import csv
import json
import math
import statistics
import sys
from pathlib import Path


def percentiles(values):
    values = sorted(values)
    return statistics.median(values), values[math.ceil(len(values) * 0.95) - 1]


def require(value, reason):
    if not value:
        raise ValueError(reason)


def check_times(rows, group):
    require(group['n'] == len(rows), "Sample count mismatch")
    for app in ('focus', 'everything'):
        values = [int(row[app + '_ns']) / 1e6 for row in rows]
        p50, p95 = percentiles(values)
        require(math.isclose(p50, group[app + '_p50']), 'Unexpected P50')
        require(math.isclose(p95, group[app + '_p95']), 'Unexpected P95')


def verify(folder):
    data = json.loads((folder / "summary.json").read_text(encoding="utf8"))
    with (folder / "samples.csv").open(encoding='utf-8-sig', newline='') as fp:
        samples = list(csv.DictReader(fp))
    n = len(samples)
    require(n == data["attempts"] == data["pass"] == data['rounds'] * len(data["queries"]),
            "Missing samples or failed pairs")
    for row in samples:
        require(row["match"] == '1' and row["hits"] == row["everything_hits"],
                "Results disagree")
        for app in ('focus', 'everything'):
            require(0 < int(row[app + '_ns']) <= int(row[app + '_parsed_ns']), 'Invalid timer')
    for index, q in enumerate(data["queries"]):
        subset = [r for r in samples if int(r["case"]) == index]
        require(all(q['query'] == r['query'] and q['group'] == r['group'] and
                    q['hits'] == int(r['hits']) for r in subset), 'Case mismatch')
        require(sorted(int(r["round"]) for r in subset) == list(range(1, data['rounds']+1)), "Missing round")
        require(abs(sum(1 if row["first"] == 'focus' else -1 for row in subset)) <= 1,
                "Unbalanced query order")
        check_times(subset, q)
    for group in data["groups"]:
        check_times([r for r in samples if group["group"] in ("all", r["group"])], group)
    print(folder.name, n, "matched query pairs")
    for file in ["desktop.json", "desktop-paced.json"]:
        source = folder / file
        if not source.is_file():
            continue
        desktop = json.loads(source.read_text(encoding="utf8"))
        require((desktop["version"], desktop["sha256"]) == (data["focus"], data["sha256"]),
                "Desktop version or corpus mismatch")
        elapsed = []
        for row in desktop["rows"]:
            q = data["queries"][row["index"]]
            require(row["query"] == q["query"] and row["hits"] == q["hits"], "Desktop count mismatch")
            elapsed.append(row["ms"])
        require(len(elapsed) == desktop["attempts"] == desktop["rounds"] * len(data["queries"]),
                "Missing desktop sample")
        require(percentiles(elapsed) == (desktop["p50"], desktop["p95"]), "Desktop stats mismatch")
        print(file, len(elapsed), "verified, P50 / P95 (ms)", *percentiles(elapsed))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("Usage: python bench/verify.py <result directories...>")
    for arg in sys.argv[1:]:
        verify(Path(arg))

