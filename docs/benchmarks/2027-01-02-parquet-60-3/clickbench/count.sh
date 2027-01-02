#!/bin/sh
# parquet-reader-against-apache 1.3: ClickBench by pg_pmu counters, serial,
# work_mem 2GB, on two sides in turn, in one worktree switched to each:
# the base of the pull request and its end. The queries run in parts that
# each end within five minutes. Before each part a quiet check: two checks
# 10 s apart with no process above 60 % of a core but this agent's and
# Codex's; a part waits up to two hours for one, and first for the end of
# a window lent to another session, while the file hold exists. Five
# readings of a query, or TRIES, after one that warms up.
# Arguments: ROUND MODE SIDES PART..., a part a list of queries.
ROUND=$1 MODE=$2 SIDES=$3
shift 3
R=$HOME/git/tessera-reader-boundary-2
S=$(cd "$(dirname "$0")" && pwd)
W=$HOME/git/tessera-rb2-count
BASE=5885c741
END=${END:?the commit at the end of the pull request}
export PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$R/target/pg19/bin/pg_config
RUNS=$S/${RUNS:-runs.txt}
quiet() {
    while [ -f "$S/hold" ]; do sleep 10; done
    n=0 t=0
    until [ $n -ge 2 ] || [ $t -ge 720 ]; do
        busy=$(ps -A -o pcpu=,comm= | awk '$1 > 60 && $2 !~ /claude|codex/')
        if [ -z "$busy" ]; then n=$((n + 1)); else n=0; fi
        t=$((t + 1))
        sleep 10
    done
    [ $n -ge 2 ] || { echo "never quiet, not run: $busy" | tee -a "$RUNS"; exit 1; }
}
pmset -g batt | head -1 | tee -a "$RUNS"
for side in $SIDES; do
    case $side in base) rev=$BASE ;; end) rev=$END ;; *) exit 1 ;; esac
    git -C "$W" switch -q --detach $rev || exit 1
    for part in "$@"; do
        quiet
        log=$S/$side-$ROUND-$MODE-$(echo "$part" | tr , _).log
        (cd "$W" && cargo clickbench run --mode "$MODE" --counters --tries ${TRIES:-5} --workers 0 \
            --work-mem 2GB --timeout 300 --deadline ${DEADLINE:-300} --queries "$part" \
            --files "$R/target/clickbench-one/hits.parquet") > "$log" 2>&1
        rc=$?
        dir=$(grep '^results:' "$log" | grep -o 'clickbench-[A-Za-z0-9]\{6\}' | tail -1)
        echo "$side $ROUND $MODE $part $(git -C "$W" rev-parse --short=8 HEAD) $dir rc=$rc" | tee -a "$RUNS"
    done
done
echo "round $ROUND $MODE done" | tee -a "$RUNS"
