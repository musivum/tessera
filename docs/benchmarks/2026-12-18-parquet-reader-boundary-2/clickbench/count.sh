#!/bin/sh
# parquet-reader-boundary 3.6: ClickBench by pg_pmu counters, Tessera
# serial, work_mem 2GB, on three sides: the base (main's code at the
# change's branch point), stage 1's end (main at stage 2's branch point)
# and stage 2's end. One round: the queries on each side in turn, in one
# worktree switched to each. Before each run a quiet check: two checks
# 10 s apart with no process above 60 % of a core but this agent's and
# Codex's; a run waits up to two hours for one, and first for the end of
# a window lent to another session, while $S/hold exists. Five readings a run
# after one that warms up. Arguments: ROUND [QUERIES [SIDES]]; MODE,
# WORKERS and TRIES from the environment, on, 0 and 5 by default.
ROUND=$1
QUERIES=${2:-"1 2 3 4 6 7 8 11 12 13 20 21 22 23 24 25 26 27 34 37 38 39 40 41 42 43"}
SIDES=${3:-"base s1 s2"}
BASE=0b4eb09c4f9f5dcf6a8a8a9a5bc42bd8f35e9562
S1=adce11e72eaac961ef6f8cc4962cc065984bddbd
S2=da66ac6fc025c004310656f9af160aa1447d183f
R=$HOME/git/tessera-reader-boundary-2
S=$R/target/bench-runs/rb2-count
W=$HOME/git/tessera-rb2-count
export PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$R/target/pg19/bin/pg_config
HITS=$R/target/clickbench-one/hits.parquet
RUNS=$S/runs.txt
LIMIT=720
quiet() {
    # A window lent to another session: no run starts while the file
    # hold exists.
    while [ -f $S/hold ]; do sleep 10; done
    n=0; t=0
    until [ $n -ge 2 ] || [ $t -ge $LIMIT ]; do
        busy=$(ps -A -o pcpu=,comm= | awk '$1 > 60 && $2 !~ /claude|codex/')
        if [ -z "$busy" ]; then n=$((n+1)); else n=0; fi
        t=$((t+1)); sleep 10
    done
    if [ $n -lt 2 ]; then echo "never quiet, not run: $busy" | tee -a $RUNS; exit 1; fi
}
pmset -g batt | head -1 | tee -a $RUNS
for side in $SIDES; do
    case $side in
        base) rev=$BASE ;;
        s1) rev=$S1 ;;
        s2) rev=$S2 ;;
        *) echo "no side $side"; exit 1 ;;
    esac
    git -C $W switch -q --detach $rev || exit 1
    [ "$(git -C $W rev-parse HEAD)" = "$(git -C $W rev-parse $rev)" ] || exit 1
    for q in $QUERIES; do
        quiet
        log=$S/$side-$ROUND-Q$q-${MODE:-on}-w${WORKERS:-0}.log
        (cd $W && cargo clickbench run --mode ${MODE:-on} --counters --tries ${TRIES:-5} \
            --workers ${WORKERS:-0} --timeout ${TIMEOUT:-300} --work-mem 2GB \
            --queries $q --files $HITS) > $log 2>&1
        rc=$?
        dir=$(grep '^results:' $log | grep -o 'clickbench-[A-Za-z0-9]\{6\}' | tail -1)
        echo "$side $ROUND Q$q ${MODE:-on} w${WORKERS:-0} $(git -C $W rev-parse --short=8 HEAD) -> $W/target/bench-runs/$dir rc=$rc" | tee -a $RUNS
    done
done
echo "round $ROUND done" | tee -a $RUNS
