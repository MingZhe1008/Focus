"""Sample one isolated Focus desktop process and only its WebView2 descendants."""
import csv
import ctypes as ct
from ctypes import wintypes as win
import json
import statistics
import sys
import time

from memory_speed import INTERVAL, MIB, SAMPLES, kernel, process_bytes


class Entry(ct.Structure):
    _fields_ = [
        ("size", win.DWORD), ("usage", win.DWORD), ("pid", win.DWORD),
        ("heap", ct.c_size_t), ("module", win.DWORD), ("threads", win.DWORD),
        ("parent", win.DWORD), ("priority", win.LONG), ("flags", win.DWORD),
        ("name", win.WCHAR * 260)
    ]


kernel.CreateToolhelp32Snapshot.argtypes = [win.DWORD, win.DWORD]
kernel.CreateToolhelp32Snapshot.restype = win.HANDLE
for enum in (kernel.Process32FirstW, kernel.Process32NextW):
    enum.argtypes = [win.HANDLE, ct.POINTER(Entry)]
    enum.restype = win.BOOL


def descendants(root):
    snap = kernel.CreateToolhelp32Snapshot(2, 0)
    if snap == win.HANDLE(-1).value:
        raise ct.WinError(ct.get_last_error())
    children = {}
    try:
        entry = Entry()
        entry.size = ct.sizeof(entry)
        ok = kernel.Process32FirstW(snap, ct.byref(entry))
        while ok:
            if entry.name.lower() == "msedgewebview2.exe":
                children.setdefault(entry.parent, []).append(entry.pid)
            ok = kernel.Process32NextW(snap, ct.byref(entry))
    finally:
        kernel.CloseHandle(snap)
    group = [root]
    for parent in group:
        group.extend(child for child in children.get(parent, []) if child not in group)
    if len(group) < 3:
        raise RuntimeError("WebView2 child processes missing")
    return group


def measure(root):
    samples = []
    for i in range(SAMPLES):
        if i:
            time.sleep(INTERVAL)
        counters = [process_bytes(pid) for pid in descendants(root)]
        if any(c["private_ws"] is None for c in counters):
            raise RuntimeError("Private WS counters unavailable")
        samples.append(dict(processes=len(counters), main_private=counters[0]["private_ws"],
                            main_total=counters[0]["total_ws"],
                            group_private=sum(c["private_ws"] for c in counters)))
    median = {k: round(statistics.median(s[k] for s in samples) / MIB, 3)
              for k in ("main_private", "main_total", "group_private")}
    print(json.dumps(dict(median_mib=median, samples_bytes=samples, interval_s=INTERVAL)))


if __name__ == "__main__":
    if sys.argv[1] == "--queries":
        with open(sys.argv[2], encoding="utf-8-sig", newline="") as stream:
            print(json.dumps([dict(query=row["query"], hits=int(row["everything_total"]))
                              for row in csv.DictReader(stream) if row["phase"] == "cold"]))
    else:
        measure(int(sys.argv[1]))
