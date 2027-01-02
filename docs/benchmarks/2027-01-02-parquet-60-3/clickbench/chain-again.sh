#!/bin/sh
# The queries that took 2 % more cycles or over in the three rounds, Q2,
# Q7, Q8, Q31, Q32 and Q41, again: twelve rounds of one reading, each on a
# server of its own, the side that goes first changing each round.
# Written before the run: a query passes within 2 % of the base's cycles
# by the median of these twelve rounds alone; of one that does not the
# cause is named from a profile. Both counts go to the record.
S=$(cd "$(dirname "$0")" && pwd)
export END=${END:?the commit at the end of the pull request} TRIES=1 RUNS=again.txt
for round in 1 2 3 4 5 6 7 8 9 10 11 12; do
    case $((round % 2)) in 1) sides="base end" ;; *) sides="end base" ;; esac
    "$S/count.sh" $round on "$sides" 2,7,8,31,32,41 || exit 1
done
echo "chain again done" | tee -a "$S/again.txt"
