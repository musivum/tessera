"""Every query's reading over the rounds of one mode, from runs.txt: the
median of a round's five readings, then the median of the rounds, and the
end over the base. `spread` is the widest of the two sides' rounds, the
largest over the smallest. Arguments: the mode, on or off, then the column
of times.csv: cycles, instructions or seconds, then a list of runs other
than runs.txt."""
import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

mode, column = sys.argv[1:3]
listed = sys.argv[3] if len(sys.argv) > 3 else "runs.txt"
here = Path(__file__).resolve().parent
runs = Path.home() / "git/tessera-rb2-count/target/bench-runs"
unit = 1 if column == "seconds" else 1e9
rounds = defaultdict(lambda: {"base": [], "end": []})
for line in (here / listed).read_text().splitlines():
    words = line.split()
    if len(words) < 7 or words[0] not in ("base", "end") or words[2] != mode:
        continue
    if words[-1] != "rc=0":
        continue
    tries = defaultdict(list)
    with open(runs / words[-2] / "times.csv") as times:
        for row in csv.DictReader(times):
            if row["outcome"] == "ok":
                tries[int(row["query"])].append(float(row[column]) / unit)
    for query, readings in tries.items():
        rounds[query][words[0]].append(statistics.median(readings))
print(f"{column}, Tessera {mode}: the medians of the rounds")
print(f"{'query':6}{'base':>10}{'end':>10}{'end/base':>10}{'spread':>9}  each round, end/base")
sums = [0, 0]
for query in sorted(rounds):
    sides = rounds[query]
    base, end = (statistics.median(sides[s]) for s in ("base", "end"))
    spread = max(max(sides[s]) / min(sides[s]) for s in ("base", "end")) - 1
    each = " ".join(f"{e / b:.3f}" for b, e in zip(sides["base"], sides["end"]))
    sums = [sums[0] + base, sums[1] + end]
    print(f"Q{query:<5}{base:10.3f}{end:10.3f}{end / base:10.3f}{spread:9.1%}  {each}")
print(f"{'sum':6}{sums[0]:10.3f}{sums[1]:10.3f}{sums[1] / sums[0]:10.3f}")
