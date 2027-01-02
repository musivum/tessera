# Tessera on `parquet` 60.3, 2027-01-02

What the move from version 58.4 to 60.3 of Apache's crate `parquet`
costs Tessera, the first pull request of the OpenSpec change
`parquet-reader-against-apache`. The crate decodes the pages that
Tessera's reader reads. The count asked whether a query of ClickBench
over Parquet, or a `COPY` into a Parquet file, takes more cycles than
before the move, and the observation of memory whether wide values need
more memory.

No size of an effect was written down before. The rule was: a query
that takes over 2 per cent more cycles is counted again on servers of
its own before it is believed.

- **Tessera**, release builds, two sides. The base is `5885c741`, `main`
  at the branch point. The end is `f072acdf` in the three rounds and
  `56773728` after them. The two differ in how a damaged number in a
  page of packed integers is refused, in tests and in texts. The branch
  moved onto a later `main` after the counts, so its commits have other
  ids there.
- **PostgreSQL** 19.0, release, without LLVM, with pg_pmu.
- **Data**: ClickBench's `hits.parquet`, 99,997,497 rows in 226 row
  groups; the files of wide values that
  [tessera-wide](../../../tools/tessera-wide/README.md) writes.
- **Machine**: Apple M5 Pro, 18 cores, 64 GB, macOS, on mains for every
  run. The other sessions of the machine agreed to each window of the
  counts. The memory and the answers were read beside other work.

## The counts

- **Method**: `cargo clickbench run --mode on --counters --tries 5
  --workers 0 --work-mem 2GB`, every query, in parts that each end
  within five minutes, after one execution that warms up. A round ran
  every part on the base, then on the end, in one worktree switched to
  each ([count.sh](clickbench/count.sh),
  [chain.sh](clickbench/chain.sh)); three rounds. A quiet check before
  each part waited for two checks 10 s apart with no process above 60
  per cent of a core, the agents' own processes, Claude's and Codex's,
  left out.
- **A query's reading** is the median of its three rounds' medians
  ([rounds.py](clickbench/rounds.py)). Cycles decide; instructions stand
  beside them.
- The plans of every part are the same to the byte on both sides.

### Every query

[on.txt](clickbench/on.txt).

- The sum takes 1.005 of the base's cycles and 1.006 of its
  instructions; the geometric mean over the 43 queries is 1.007.
- Q11 and Q12 take 0.963 and 0.981, at 0.964 and 0.981 of the
  instructions. Q16's 0.945 stands at 1.005 of the instructions: its
  rounds spread by 8.5 per cent.
- By cycles, two queries lie more than 2 per cent below the base, 35
  within 2 per cent and six above: Q2, Q7, Q8, Q31, Q32 and Q41. The
  median query takes 1.007.

### The six again

Twelve rounds of one reading a query, each side of a round on a server
of its own, the side that goes first changing each round
([chain-again.sh](clickbench/chain-again.sh), where the rule was written
before the run; [again.txt](clickbench/again.txt)). The interval is the
95 per cent one of the ratio of medians, by drawing the rounds again
([intervals.py](clickbench/intervals.py)):

| query | base, G cycles | end/base | interval       | instructions |
|-------|----------------|----------|----------------|--------------|
| Q2    | 0.451          | 1.060    | 1.022 to 1.092 | 1.009        |
| Q7    | 1.342          | 0.975    | 0.949 to 1.004 | 1.001        |
| Q8    | 0.624          | 1.043    | 1.031 to 1.101 | 1.021        |
| Q31   | 14.205         | 1.025    | 1.021 to 1.032 | 1.045        |
| Q32   | 16.646         | 1.022    | 1.017 to 1.025 | 1.034        |
| Q41   | 0.108          | 1.023    | 1.008 to 1.039 | 1.034        |

Q7 passes. The other five do take more cycles: Q31 and Q32 about 0.36 G,
under a tenth of a second, and Q2, Q8 and Q41 about 0.027 G or less,
some 7 ms.

### Where the cycles go

Profiles of the five on both sides, the backend's stack once a
millisecond for 20 or 25 s ([profiles.txt](clickbench/profiles.txt)).
The machine was idle for Q31, Q32 and Q41 and busy for Q2 and Q8; only
the shares are used. A side has some 15,000 to 19,000 samples, so the
difference of two shares near a third is sure to about one per cent of
the query by their count alone.

- Inside the crate's iterator over batches, with all that it calls
  ([inside.py](clickbench/inside.py)), lie 1.3 of Q31's 2.5 per cent of
  growth, 1.6 of Q32's 2.2, 2.2 of Q8's 4.3, 3.4 of Q2's 6.0, and as
  much as all of Q41's. The rest is spread thin and was not found.
- Tessera's own reader changed little for these queries: a wrapper of
  the pages that looked for integers to lay out again stays on 32-bit
  columns only, one call a page less on the others. So the rest may come
  from the crate too, or from how the compiler joins its code with ours;
  the profiles do not tell these apart.
- These queries read short runs of rows or windows of 1,024, each by a
  call of the crate. Fewer calls, by masks in place of short runs, are
  among the ways the comparison of the readers weighs.

### The answers

`cargo clickbench check --modes on,off` at the end: the answers of 42
queries are the same with Tessera on and off
([check.txt](clickbench/check.txt)). This compares the two executors on
the new version, not the new version with the old. Q29 was left out:
with Tessera off it did not end in 300 s in the record
[before this one](../2027-01-01-parquet-wide-values/README.md).

## The writer

The family `copy` of [bench/pg](../../../bench/pg/README.md) at scale 1,
`450a04da`, the `main` the branch stands on, against the branch at
`c4e14998`: four rounds of three readings, the side that goes first
changing each round, by a rule written before
([copy.sh](copy/copy.sh), [ratios.txt](copy/ratios.txt)). Mode off writes
the same rows as CSV by the core, which the move does not touch.

| table                       | base, M cycles | end/base | instructions |
|-----------------------------|----------------|----------|--------------|
| 8 integers, 2 M rows        | 582            | 0.837    | 0.860        |
| the same, uncompressed      | 570            | 0.845    | 0.860        |
| 60 integers, 250 000 rows   | 644            | 0.877    | 0.841        |
| columns that repeat, 1 M    | 279            | 0.814    | 0.869        |
| strings and integers, 500 K | 276            | 0.950    | 0.968        |
| URLs, 200 000 rows          | 129            | 0.997    | 0.997        |
| the same, uncompressed      | 53             | 0.962    | 0.991        |
| CSV by the core, seven      |                | 0.994 to 1.010 | 1.000  |

Nothing is slower. The tables of integers gain most; where the gain lies
was not looked for. With two workers the 8 integers, the one table large
enough at this scale for a copy in parallel, take 0.868. The files are
the same in size within 0.6 per cent ([files.txt](copy/files.txt), the
plans too).

## The memory

`tessera-wide run --deadline 300` on each side, each statement in a
backend of its own without parallel workers
([memory.sh](memory/memory.sh)). A reading is the backend's
`phys_footprint_peak`. Ten files of values of 1, 4 and 17 MiB, plain, in
`DELTA_BYTE_ARRAY` and through a dictionary, and one page of a gigabyte;
five statements on each ([wide.txt](memory/wide.txt)).

- No statement fails on either side.
- Scans peak at the base's memory within 14 MiB, and `ANALYZE` within
  63 MiB, but for four scans of `delta-4MiB`, where the base took 2 GB
  more than the end. Two more readings of the base
  ([again.sh](memory/again.sh)) gave the end's peaks within 1 MiB: the
  2 GB did not come again. Its cause was not looked for, so a rare
  excess of either version is not ruled out.

## The bounds of floats

The new version gives a chunk of only `NaN` the bounds `NaN`, where it
had none, and leaves the footer's older pair of bounds, `min` and `max`,
empty in a column of floats. Each side wrote one file with a column of
only `NaN`, one of numbers and `NaN`, one of numbers and one of `NULL`
and `NaN` ([file.sql](floats/file.sql)), and DuckDB 2.0.0 and 1.4.3 read
both by ten clauses ([duck.py](floats/duck.py),
[answers.txt](floats/answers.txt)). One answer of the twenty changed, from
wrong to right: `= NaN` over numbers and `NaN` finds none of its 500
rows by DuckDB 2.0.0 in the old file and all of them in the new. By
1.4.3 it finds none in either; the other answers are right in both. No
other reader was tried.

## The files

- [runs.txt](clickbench/runs.txt) and
  [runs-again.txt](clickbench/runs-again.txt): every run of the counts
  in order, with its id under `target/bench-runs/`.
- [readings.txt](clickbench/readings.txt) and
  [readings-again.txt](clickbench/readings-again.txt): every reading of
  every run.
- [profile.sh](clickbench/profile.sh), [top.py](clickbench/top.py): how
  the profiles were taken and read.
- [copy/runs.txt](copy/runs.txt), [copy/readings.txt](copy/readings.txt),
  [copy/ratio.py](copy/ratio.py): the runs and the readings of the
  writer, and how the ratios are made.
- [pg_settings.txt](clickbench/pg_settings.txt): the server's settings.
- [source-base.txt](clickbench/source-base.txt),
  [source-end.txt](clickbench/source-end.txt): the hashes of the
  libraries.
