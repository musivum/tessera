#!/bin/bash
# What the move costs the writer: the family copy of bench/pg on the base
# of the pull request and on its end, cycles and instructions by pg_pmu.
# Written before the run. Serially, mode on writes each table to Parquet
# and mode off writes the same rows as CSV by the core, which the move
# does not touch, so mode off is the control; with two workers mode on
# also joins the workers' footers. Four rounds of three readings, the side
# that goes first changing each round. A case of Parquet passes within 2 %
# of the base's cycles by the median of the rounds' medians; one that does
# not is counted in eight rounds more before it is believed.
set -uo pipefail
S=$(cd "$(dirname "$0")" && pwd)
R=$HOME/git/tessera-reader-boundary-2
W=$HOME/git/tessera-rb2-count
BASE=450a04da
END=${END:?the commit at the end of the pull request}
SDK=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$R/target/pg19/bin/pg_config PGPORT=5481
OUT=$S/${OUT:-copy.txt}
quiet() {
    n=0 t=0
    until [ $n -ge 2 ] || [ $t -ge 360 ]; do
        busy=$(ps -A -o pcpu=,comm= | awk '$1 > 60 && $2 !~ /claude|codex/')
        if [ -z "$busy" ]; then n=$((n + 1)); else n=0; fi
        t=$((t + 1)); sleep 5
    done
    [ $n -ge 2 ] || { echo "never quiet: $busy" | tee -a "$OUT"; exit 1; }
}
install() {
    case $1 in base) rev=$BASE ;; end) rev=$END ;; esac
    git -C "$W" switch -q --detach "$rev" || exit 1
    (cd "$W" && make -j8 PG_CONFIG="$PG_CONFIG" PG_SYSROOT="$SDK" \
        && make install PG_CONFIG="$PG_CONFIG" PG_SYSROOT="$SDK") > "$S/copy-make-$1.log" 2>&1 || exit 1
}
pmset -g batt | head -1 | tee -a "$OUT"
last=
for round in ${ROUNDS:-1 2 3 4}; do
    case $((round % 2)) in 1) sides="base end" ;; *) sides="end base" ;; esac
    for side in $sides; do
        [ "$side" = "$last" ] || install "$side"
        last=$side
        cd "$W" || exit 1
        [ -d target/bench-runs/pgdata-bench ] || METRIC=cycles bench/pg/run.sh setup 1 > "$S/copy-setup.log" 2>&1 || exit 1
        for metric in cycles instructions; do
            for workers in 0 2; do
                quiet
                log=$S/copy-$side-$round-$metric-$workers.log
                METRIC=$metric CASES=${CASES:-_table} bench/pg/run.sh measure copy $workers > "$log" 2>&1
                rc=$?
                echo "$side $round $metric w$workers $(git rev-parse --short=8 HEAD) $(grep -o 'pg-copy-[A-Za-z0-9-]*$' "$log" | tail -1) rc=$rc" | tee -a "$OUT"
            done
        done
    done
done
echo "copy done" | tee -a "$OUT"
