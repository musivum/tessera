#!/bin/sh
# Three rounds of the base and the end, Tessera on, every query.
S=$(cd "$(dirname "$0")" && pwd)
export END=${END:?the commit that moves Tessera}
for round in 1 2 3; do
    "$S/count.sh" $round on "base end" 1-16 17-23 24-28,30-33 29,36-43 34,35 || exit 1
done
echo "chain on done" | tee -a "$S/runs.txt"
