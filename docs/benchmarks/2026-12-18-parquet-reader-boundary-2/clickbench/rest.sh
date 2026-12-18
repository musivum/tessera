#!/bin/sh
# What the chain had left when it was stopped at 19:14 between runs:
# the last three queries of the second round on stage 2's end, then the
# rest of the chain as chain.sh runs it, and a third round of Q27 on
# each side, whose cycles moved by 6 % between rounds on the same count
# of instructions.
D=$(cd $(dirname $0) && pwd)
R=$HOME/git/tessera-reader-boundary-2
S=$R/target/bench-runs/rb2-count
W=$HOME/git/tessera-rb2-count
sh $D/count.sh 2 "41 42 43" "s2" || exit 1
sh $D/count.sh 3 "27" || exit 1
sh $D/count.sh all "$(seq -s ' ' 1 43)" "base s2" || exit 1
MODE=off sh $D/count.sh off "3 21" || exit 1
WORKERS=4 sh $D/count.sh w4 "3 13" || exit 1
git -C $W switch -q --detach $(sed -n 's/^S2=//p' $D/count.sh) || exit 1
(cd $W && PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk \
    PG_CONFIG=$R/target/pg19/bin/pg_config cargo clickbench check --modes on,off \
    --work-mem 2GB --files $R/target/clickbench-one/hits.parquet) > $S/check.txt 2>&1
echo "check rc=$?" | tee -a $S/runs.txt
echo "chain done" | tee -a $S/runs.txt
