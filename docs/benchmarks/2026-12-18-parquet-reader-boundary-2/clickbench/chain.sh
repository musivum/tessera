#!/bin/sh
# parquet-reader-boundary 3.6, the whole count in order, under
# caffeinate -i: the paths of each side; two rounds of the set on the
# base, stage 1's end and stage 2's end; every one of the 43 queries in
# one pair, the base and stage 2's end; the wrapper's rows and a parallel
# plan on each side; the answers of stage 2's end, Tessera on against off.
D=$(cd $(dirname $0) && pwd)
R=$HOME/git/tessera-reader-boundary-2
S=$R/target/bench-runs/rb2-count
W=$HOME/git/tessera-rb2-count
# A side's paths are kept: a chain started again does not take them again.
for side in base s1 s2; do
    [ -s $S/explain-$side.txt ] || sh $D/explain.sh $side $S/explain-$side.txt || exit 1
done
sh $D/count.sh 1 || exit 1
sh $D/count.sh 2 || exit 1
sh $D/count.sh all "$(seq -s ' ' 1 43)" "base s2" || exit 1
MODE=off sh $D/count.sh off "3 21" || exit 1
WORKERS=4 sh $D/count.sh w4 "3 13" || exit 1
git -C $W switch -q --detach $(sed -n 's/^S2=//p' $D/count.sh) || exit 1
(cd $W && PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk \
    PG_CONFIG=$R/target/pg19/bin/pg_config cargo clickbench check --modes on,off \
    --work-mem 2GB --files $R/target/clickbench-one/hits.parquet) > $S/check.txt 2>&1
echo "check rc=$?" | tee -a $S/runs.txt
echo "chain done" | tee -a $S/runs.txt
