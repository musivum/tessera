# The Parquet reader's boundary, stage 2, 2026-12-18

The count of stage 2 of the OpenSpec change `parquet-reader-boundary`.
Stage 2 moves the pass that chooses a group's rows out of the Parquet
node: the reader of a row group, in `crates/tessera-parquet`, now runs
the clauses' steps, a step of the statistics, a step of each clause's
dictionary and a step of each window of a clause's column, and makes
the group's selection. The node asks for the steps one at a time and
reads the selection. The count asked whether a query of ClickBench
takes more cycles than at the base or than at stage 1's end. Cycles
decide; instructions stand beside them.

- **Tessera**, release builds, three sides. The base is `0b4eb09c`,
  the base of stage 1. Stage 1's end is `adce11e7`, `main` at the
  branch point of stage 2. Stage 2's end is `da66ac6f`, the last
  commit of the branch that changes code. The branch was rebased after
  the count, over fixes of the reading of delta-encoded pages, which
  `hits.parquet` has none of: its commits have other ids since, and the
  same product code.
- **PostgreSQL** 19.0, release, without LLVM, with pg_pmu;
  `hits.parquet`, 99,997,497 rows in 226 row groups.
- **Method**: `cargo clickbench run --mode on --counters --tries 5
  --workers 0 --work-mem 2GB --queries <n>`, one query a run, the
  medians of the five readings each run keeps after one that warms up.
  A round ran the set on each side in turn, in one worktree switched to
  each side ([count.sh](clickbench/count.sh)), which takes the mode,
  the workers and the timeout from the environment. The chain of
  rounds ([chain.sh](clickbench/chain.sh)) was stopped between runs
  when the machine was lent, and its rest ran by
  [rest.sh](clickbench/rest.sh). A quiet check before each run waited
  for two checks 10 s apart with no process above 60 per cent of a
  core, and for the end of a window lent to another session.
- **The set**, 26 queries, each with what it reads: "The set" of
  [stage 1's record](../2026-12-10-parquet-reader-boundary/README.md)
  lists them. Q3 and Q21 also ran with Tessera off, the wrapper's rows;
  Q3 and Q13 with four workers.
- **Machine**: Apple M5 Pro, 18 cores, 64 GB, on mains for every run.
  The other sessions of the machine agreed to each window; the count
  paused four times for their builds and tests
  ([runs.txt](clickbench/runs.txt)).
- **Files**: [runs.txt](clickbench/runs.txt), every run in order with
  its id under `target/bench-runs/`, the pauses and the round cut short;
  [readings.txt](clickbench/readings.txt), every reading of every run;
  [pairs.txt](clickbench/pairs.txt), every pair as `tessera-clickbench
  report` printed it, by [pairs.sh](clickbench/pairs.sh); the settings
  ([pg_settings.txt](clickbench/pg_settings.txt)) and the libraries'
  hashes ([source-base.txt](clickbench/source-base.txt),
  [source-end.txt](clickbench/source-end.txt)) of the pair of every
  query.

## The set

Stage 2's end over the base and over stage 1's end, two pairs
([pairs.txt](clickbench/pairs.txt), rounds 1 and 2). The set's sum of
cycles: 1.000 and 0.985 of the base's, 0.993 and 1.005 of stage 1's;
of instructions, 0.990 of the base's and 1.000 of stage 1's in both.

- No query takes more than 2 per cent more cycles than the base in both
  pairs, but Q27: 1.022 and 1.067. See below.
- Q1, the control: 1.048 and 0.944 of the base's cycles; the base's own
  Q1 moved by 2 per cent between its rounds.
- Q2 and Q8 take 0.77 to 0.89 of stage 1's cycles at its instructions.
  Stage 1's record found Q2's excess in the frees of the clause pass's
  arrays, which the macOS allocator reclaims late; stage 2 probably
  frees fewer of them, which no profile here shows. Against the base,
  both are within 2 per cent in one pair at least.
- Q3, Q4 and Q7 keep stage 1's gain: 0.89 to 0.94 of the base's cycles,
  0.84 to 0.88 of its instructions.
- Q25 and Q26, text sized for a sort, take the base's cycles within 2
  per cent in one pair at least, Q27 see below; none takes fewer, so
  the hypothesis that they might did not show.
- Instructions against stage 1's end move by no more than 1 per cent
  but Q1's, 1.3 per cent fewer: it reads no column, so its instructions
  are the work of a group and of a batch, which stage 2 changed.

## Q27

Q27, `SearchPhrase <> ''` ordered by `EventTime`, took 1.022 and 1.067
of the base's cycles in the two pairs, at 1.012 of its instructions,
which stage 1 already took: against stage 1's end, 1.0001. A third
round took 1.001 of the base's cycles and 0.996 of stage 1's. With the
deferred reclaim of macOS's allocator off for the server,
`MallocDeferredReclaim=0`, as stage 1 did for Q2, two pairs took 1.007
and 0.995 ([pairs.txt](clickbench/pairs.txt), "Q27 with
MallocDeferredReclaim=0"). The excess is the allocator's, not the
reader's.

## Every query

All 43 queries, one pair, base and stage 2's end
([pairs.txt](clickbench/pairs.txt), "Every query"): the sum takes 0.995
of the base's cycles and 0.983 of its instructions. Four queries took
more than 2 per cent more cycles, and each was counted again:

- Q11, 1.045: 1.017 and 0.996 in the set's pairs.
- Q20, 1.084: 0.983 and 1.041 in the set's pairs.
- Q27, 1.071: see above.
- Q15, 1.027: 1.002 in a second pair, at 1.011 of the instructions,
  which stage 1 already took: its end runs 58.36 G instructions to
  stage 2's 58.38 ([pairs.txt](clickbench/pairs.txt), "Q15").

## Tessera off and four workers

- Tessera off ([pairs.txt](clickbench/pairs.txt), "Tessera off"): Q3
  1.006 of the base's cycles and 1.002 of stage 1's, Q21 0.992 and
  0.995, at their instructions.
- Four workers ([pairs.txt](clickbench/pairs.txt), "Four workers"):
  Q3 0.938 of the base's cycles and 0.949 of stage 1's, Q13 0.987 and
  0.999.

## The paths

Each query of the set under `EXPLAIN (ANALYZE, TIMING off)` on each
side ([explain.sh](clickbench/explain.sh),
[explain-base.txt](clickbench/explain-base.txt),
[explain-s1.txt](clickbench/explain-s1.txt),
[explain-s2.txt](clickbench/explain-s2.txt)): the three files are the
same but for their first line and the buffers of 12 plannings, read
from disk on one side and from the cache on the other: the same rows,
`Row Groups Skipped` and `Values Decoded` in each plan.

## The answers

`cargo clickbench check --modes on,off` of every query at stage 2's
end ([check.txt](clickbench/check.txt)): all 43 answers the same with
Tessera on and off.

## The machine code

`tessera-bench --base adce11e7 --disasm --module parquet`, stage 2's
end against stage 1's ([parquet.txt](disasm/parquet.txt)), and the
frames of the reading path ([frames.txt](disasm/frames.txt),
`tools/binary-stack-usage`). The node's `batch_column`, 448 bytes,
and `batch_bytes`, 512, and the group's entries of values, bytes and
text keep their frames; `next_batch` takes 160 bytes against 432, and
`select_rows` 352 against 1152. The loops that make a batch's values
change by a few instructions outside them. The new step,
`GroupReader::select`, takes 1600 bytes, once a step; the group's
start 640 against 336, once a group. Nothing on a batch's path grew.

## The base against itself

The base ran the set in both rounds. Round against round, its queries
moved by up to 6 per cent, Q6 and Q38, and its sum by 1
([pairs.txt](clickbench/pairs.txt), "The base against itself"): a
query over 2 per cent in one pair alone is read as this spread.
