#!/bin/sh
# The peak memory of a backend over the tool's files of wide values, at
# the base and at the end, in the count's worktree switched to each. Then
# the answers of ClickBench at the end, Tessera on against off.
R=$HOME/git/tessera-reader-boundary-2
W=$HOME/git/tessera-rb2-count
T=$HOME/git/tessera-wide-values
BASE=5885c741
END=${END:?the commit at the end of the pull request}
export PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$R/target/pg19/bin/pg_config
for rev in $BASE $END; do
    git -C "$W" switch -q --detach $rev || exit 1
    (cd "$T" && cargo run -q --release -p tessera-wide -- run --deadline 300 --source "$W")
    echo "$rev wide rc=$?"
done
cd "$W" && cargo clickbench check --modes on,off --workers 4 --work-mem 2GB --queries 1-28,30-43 \
    --files "$R/target/clickbench-one/hits.parquet"
echo "check at $END rc=$?"
