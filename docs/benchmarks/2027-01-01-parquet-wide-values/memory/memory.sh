#!/bin/sh
# The peak memory of a backend, base and end: the tool's files of wide
# values, then ClickBench's Q21 to Q24, Tessera off and on.
# The base's worktree is the count's, switched to it.
R=$HOME/git/tessera-reader-boundary-2
S=$(cd "$(dirname "$0")" && pwd)
W=$HOME/git/tessera-rb2-count
T=$HOME/git/tessera-wide-values
Q=$T/bench/clickbench/queries.sql
export PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$R/target/pg19/bin/pg_config
git -C "$W" switch -q --detach eed96186 || exit 1
cd "$T" || exit 1
make -s clean > /dev/null  # built before for another PostgreSQL
for side in ${SIDES:-end base}; do
    case $side in base) source="--source $W" ;; end) source= ;; esac
    cargo run -q --release -p tessera-wide -- run --deadline 300 $source
    echo "$side wide rc=$?"
    cargo run -q --release -p tessera-wide -- run --deadline 300 $source \
        --file "$R/target/clickbench-one/hits.parquet" \
        --query "$(sed -n 21p "$Q" | tr -d ';')" --query "$(sed -n 22p "$Q" | tr -d ';')" \
        --query "$(sed -n 23p "$Q" | tr -d ';')" --query "$(sed -n 24p "$Q" | tr -d ';')"
    echo "$side hits rc=$?"
done
