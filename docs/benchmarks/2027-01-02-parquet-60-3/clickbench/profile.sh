#!/bin/bash
# Where the cycles of a query go on each side: the stacks of the backend,
# once a millisecond for SECS seconds, while the query runs in a loop.
# Arguments: QUERY TRIES SECS.
set -uo pipefail
Q=$1 TRIES=$2 SECS=$3
R=$HOME/git/tessera-reader-boundary-2
S=$(cd "$(dirname "$0")" && pwd)
W=$HOME/git/tessera-rb2-count
export PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$R/target/pg19/bin/pg_config
for side in base end; do
    case $side in base) rev=5885c741 ;; end) rev=f072acdf ;; esac
    git -C "$W" switch -q --detach $rev || exit 1
    (cd "$W" && cargo clickbench run --mode on --counters --tries "$TRIES" --workers 0 --work-mem 2GB \
        --timeout 300 --deadline 280 --queries "$Q" --files "$R/target/clickbench-one/hits.parquet") \
        > "$S/prof-$side-q$Q.log" 2>&1 &
    job=$!
    pid=
    for _ in $(seq 1 1200); do
        pid=$(ps -Ao pid=,pcpu=,command= | awk '/postgres: .* clickbench \[local\]/ && $2 > 50 {print $1; exit}')
        [ -n "$pid" ] && break
        kill -0 $job 2>/dev/null || break
        sleep 0.2
    done
    sleep 4
    [ -n "$pid" ] && sample "$pid" "$SECS" 1 -file "$S/prof-$side-q$Q.sample" > /dev/null 2>&1
    wait $job; echo "$side q$Q rc=$? pid=$pid"
done
