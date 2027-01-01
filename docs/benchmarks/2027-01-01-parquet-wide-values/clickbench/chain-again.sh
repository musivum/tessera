#!/bin/sh
# The three queries that took over 2 % more cycles in the three rounds
# with Tessera off, Q17, Q19 and Q36, again. Their rounds disagreed by up
# to 9 % at equal instructions, plans and settings, while the readings of
# one run agreed: a run reads on one connection, so its five readings are
# one draw of whatever moves them. Here a round is one reading on a server
# of its own, twelve rounds, the side that goes first changing each round.
# Written before the run: a query passes within 2 % of the base's cycles
# by the median of these twelve rounds alone; one that does not is
# profiled. Both counts go to the record.
S=$(cd "$(dirname "$0")" && pwd)
export END=adb86572 TRIES=1 RUNS=again.txt
for round in 1 2 3 4 5 6 7 8 9 10 11 12; do
    case $((round % 2)) in 1) sides="base end" ;; *) sides="end base" ;; esac
    "$S/count.sh" $round off "$sides" 17,19,36 || exit 1
done
echo "chain again done" | tee -a "$S/again.txt"
