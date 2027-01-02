#!/usr/bin/env python3
"""The 95 per cent interval of end/base in cycles, by query: the ratio of
the medians over the rounds, the rounds drawn again in pairs 10,000 times
with one seed. Argument: a readings file of this record with one reading a
query, side and round."""
import random, statistics as st, sys

rows = [l.split() for l in open(sys.argv[1])][1:]
rounds = {}
for side, n, _mode, _run, query, _try, _s, _ins, cycles, outcome in rows:
    assert outcome == "ok"
    rounds.setdefault(query, {}).setdefault(int(n), {})[side] = int(cycles)
random.seed(1)
for query, by_round in sorted(rounds.items(), key=lambda kv: int(kv[0][1:])):
    pairs = list(by_round.values())

    def ratio(drawn):
        return st.median(p["end"] for p in drawn) / st.median(p["base"] for p in drawn)

    drawn = sorted(ratio(random.choices(pairs, k=len(pairs))) for _ in range(10000))
    print(f"{query:4} {len(pairs)} rounds {ratio(pairs):.3f} {drawn[250]:.3f} to {drawn[9749]:.3f}")
