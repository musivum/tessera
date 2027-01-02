#!/usr/bin/env python3
"""The family copy on two sides: of each case the median of the rounds'
medians, and end/base of each round. Arguments: the list of runs and the
directory that holds them."""
import csv, statistics as st, sys
from collections import defaultdict
from pathlib import Path

seen = defaultdict(lambda: defaultdict(dict))
for line in open(sys.argv[1]):
    w = line.split()
    if len(w) != 7 or w[0] not in ("base", "end"):
        continue
    side, n, metric, workers, _rev, run, rc = w
    assert rc == "rc=0", line
    readings = defaultdict(list)
    with open(Path(sys.argv[2]) / run / "timings.csv") as f:
        for r in csv.DictReader(f):
            readings[r["test"], r["mode"]].append(float(r["reading"]))
    for (case, mode), values in readings.items():
        seen[metric, workers, mode, case][side][int(n)] = st.median(values)
what = {("w0", "on"): "Parquet", ("w0", "off"): "CSV by the core, the control",
        ("w2", "on"): "Parquet, two workers", ("w2", "off"): "Parquet, the backend alone"}
print("millions, the median of the rounds' medians; then end/base of each round")
print(f"{'':12} {'case':13} {'base':>8} {'end':>8} {'end/base':>8}")
for (metric, workers, mode, case), s in sorted(seen.items(), key=lambda kv: (kv[0][0], kv[0][1], kv[0][2] == "off", kv[0][3])):
    b, e = (st.median(s[x].values()) for x in ("base", "end"))
    each = " ".join(f"{s['end'][n] / s['base'][n]:.3f}" for n in sorted(s["base"]) if n in s["end"])
    print(f"{metric:12} {case:13} {b/1e6:8.1f} {e/1e6:8.1f} {e/b:8.3f}  {each}  {what[workers, mode]}")
