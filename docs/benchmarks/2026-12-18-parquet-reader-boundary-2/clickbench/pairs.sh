#!/bin/sh
# Every pair of the count as tessera-clickbench report prints it, from
# runs.txt: a round's runs of one side make one column. The first three
# runs of round 1 on the base, cut short when the machine was lent, are
# left out: the base ran those queries again in the round.
R=$HOME/git/tessera-reader-boundary-2
S=$R/target/bench-runs/rb2-count
T=$HOME/git/tessera-rb2-count/target/release/tessera-clickbench
dirs() {  # side round: the run directories, after the cut round's note
    awk -v s="$1" -v r="$2" '/^round 1 cut short/ {cut = 1}
        $1 == s && $2 == r && / rc=0$/ && (cut || r != "1") {print $8}' $S/runs.txt
}
pair() {  # title, then the sides of one round, the first the reference
    title=$1 round=$2; shift 2
    printf '## %s\n' "$title"
    set -- $(for side in "$@"; do dirs $side $round; done)
    $T report "$@"
    printf '\n'
}
cat <<'HEAD'
# Each pair as `tessera-clickbench report` printed it: billions of
# cycles and instructions, the medians of each run's five readings; A is
# the base, `0b4eb09c`, B stage 1's end, `adce11e7`, C stage 2's end,
# `da66ac6f`; where a title names two sides, B is the second. X/A
# lower is better.

HEAD
pair "Round 1, the set: base, stage 1, stage 2" 1 base s1 s2
pair "Round 2, the set: base, stage 1, stage 2" 2 base s1 s2
pair "Round 3, Q27: base, stage 1, stage 2" 3 base s1 s2
pair "Q27 with MallocDeferredReclaim=0, pair 1: base, stage 2" q27r1 base s2
pair "Q27 with MallocDeferredReclaim=0, pair 2: base, stage 2" q27r2 base s2
pair "Every query, one pair: base, stage 2" all base s2
pair "Q15, a second pair: base, stage 1, stage 2" q15 base s1 s2
pair "Tessera off: base, stage 1, stage 2" off base s1 s2
pair "Four workers: base, stage 1, stage 2" w4 base s1 s2
printf '## The base against itself, the set: round 1, round 2\n'
$T report $(dirs base 1) $(dirs base 2)
