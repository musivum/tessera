#!/bin/sh
# Three rounds of the base and the end, Tessera off, the queries in parts
# of some 40 s at a time of each. Six executions of Q24, 101 s, and of
# Q30, 75 s, pass five minutes: one reading and two, each after one that
# warms up. Q29 and Q33, over 300 s and 156 s, are left out.
S=$(cd "$(dirname "$0")" && pwd)
export END=adb86572
for round in 1 2 3; do
    for side in base end; do
        "$S/count.sh" $round off $side 1-5 6-8,11 9,12 10,13 14-16 17,18,20 19 \
            21,22 23,43 25-27,39 28,38 31,40 32,37 34 35,41 36,42 || exit 1
        TRIES=1 "$S/count.sh" $round off $side 24 || exit 1
        TRIES=2 "$S/count.sh" $round off $side 30 || exit 1
    done
done
echo "chain off done" | tee -a "$S/runs.txt"
