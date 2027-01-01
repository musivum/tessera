# Wide values of Parquet, the first pull request, 2027-01-01

The counts, times and memory of the first pull request of the OpenSpec
change `parquet-wide-values`. It cuts the strings of a column that pass
one allocation of PostgreSQL, 1 GB, into several, and bounds the sample
of `ANALYZE` by an estimate of 256 MiB. The count asked whether a query
of ClickBench, whose strings all fit one allocation, takes more cycles
than at the base. The observation of memory asked whether files of wide
values read at all, and with how much memory.

The hypotheses, written before: no query moves; every file reads, and
where the base read one, the peak of memory is the base's.

- **Tessera**, release builds, two sides. The base is `eed96186`, `main`
  at the branch point. The end is `adb86572`, the last commit of the
  branch that changes code. The branch moved onto a later `main` after
  the counts, so its commits have other ids there; `main` had gained the
  texts of some errors and changes of tools.
- **PostgreSQL** 19.0, release, without LLVM, with pg_pmu.
- **Data**: ClickBench's `hits.parquet`, 99,997,497 rows in 226 row
  groups; the files of wide values that
  [tessera-wide](../../../tools/tessera-wide/README.md) writes.
- **Machine**: Apple M5 Pro, 18 cores, 64 GB, macOS, on mains for every
  run. The other sessions of the machine agreed to each window.

## The counts

- **Method**: `cargo clickbench run --counters --tries 5 --workers 0
  --work-mem 2GB`, the queries in parts that each end within five
  minutes, after one execution that warms up. A round ran every part on
  the base, then on the end, in one worktree switched to each
  ([count.sh](clickbench/count.sh)); three rounds
  ([chain-on.sh](clickbench/chain-on.sh),
  [chain-off.sh](clickbench/chain-off.sh)). A quiet check before each
  part waited for two checks 10 s apart with no process above 60 per
  cent of a core.
- **A query's reading** is the median of its three rounds' medians
  ([rounds.py](clickbench/rounds.py)). It passes within 2 per cent of
  the base's cycles. Cycles decide; instructions stand beside them.
- **Departures from the plan.** The times come from the same runs, which
  count and time together, and not from rounds of their own. There was
  no round after the one commit that changes the making of strings: the
  rounds at the end count it, and its machine code was read instead.
  With Tessera off, Q29 and Q33 are left out, since one execution takes
  over 300 s and 156 s; Q24 has one reading a round and Q30 two, for the
  same five minutes. Three queries were counted again, as "Tessera off"
  says. The tables come from `rounds.py`, since `cargo clickbench
  report` compares whole runs and does not join the parts of a round.

### Tessera on

Every query, [on.txt](clickbench/on.txt).

- The sum takes 1.001 of the base's cycles and 1.000 of its
  instructions. No query takes over 2 per cent more cycles: the largest
  ratios are Q34's, 1.013, and Q1's, 1.012. Q2 takes 0.919 and Q41
  0.972, at the base's instructions: the spread of their rounds is as
  wide.
- Q39, Q42 and Q43, the shortest queries, take 1.003 of the base's
  instructions. The likely cause is that a column's information grew
  from 16 bytes to 24, which a batch finds by one instruction more.
- The rounds of one side spread by more than 5 per cent for Q1, 73.5 per
  cent, Q2, Q16, Q17, Q30, Q31, Q32 and Q41. Q1 reads no column and
  takes 35 ms; in the third round of the end its five readings grew from
  236 to 278 million cycles at the same instructions, where the other
  rounds took 143.

### Tessera off

41 queries, [off.txt](clickbench/off.txt).

- The sum takes 1.001 of the base's cycles and 1.000 of its
  instructions. No query's instructions move by more than 1 in 1000.
- Three queries took over 2 per cent more cycles, past the plan's bound:
  Q36 1.050, Q17 1.034 and Q19 1.030. Each took fewer cycles than the
  base in one of its rounds, as low as 0.971, 0.926 and 0.911. Q32,
  0.970, and Q16, 0.979, moved the other way.
- The plans and the settings of the six runs of each query are the same
  to the byte. All three queries fill a large hash table of PostgreSQL's
  own; Q36 reads no string. The five readings of a run lie close
  together for Q17, while runs differ by 9 per cent: a run reads on one
  connection of one server, so its readings are not independent, and
  three rounds are three draws.
- So the three were counted again, twelve rounds of one reading, each on
  a server of its own, the side that goes first changing each round
  ([chain-again.sh](clickbench/chain-again.sh), where the rule was
  written before the run: the same 2 per cent, by the new rounds alone).
  All three pass, [again.txt](clickbench/again.txt). The interval is the
  95 per cent one of the ratio of medians, by resampling the rounds:

  | query | end/base | interval       | spread of a side |
  |-------|----------|----------------|------------------|
  | Q17   | 0.993    | 0.937 to 1.054 | 14.5 %           |
  | Q19   | 1.011    | 0.986 to 1.059 | 13.7 %           |
  | Q36   | 1.004    | 0.994 to 1.022 | 5.6 %            |

- What this does not show: an excess of 2 per cent in Q17 or Q19 would
  be lost in such a spread. The instructions say that the work did not
  grow. Queries that read the same kinds of columns without a large hash
  table stay at the base: Q20 takes 1.003, and Q25, Q26 and Q27 take
  0.991 to 0.996. What moves the cycles of a large hash table from one
  server to the next was not looked for.

### The answers

`cargo clickbench check --modes on,off` at the end: the answers of 42
queries are the same with Tessera on and off
([check.txt](clickbench/check.txt)). Q29 has no reference: with Tessera
off it does not end in 300 s.

## The memory

`tessera-wide run --deadline 300` on each side, each statement in a
backend of its own without parallel workers
([memory.sh](memory/memory.sh)). A reading is the backend's
`phys_footprint_peak`.

### Files of wide values

Ten files of values of 1, 4 and 17 MiB, plain, in `DELTA_BYTE_ARRAY` and
through a dictionary, and one page of a gigabyte; five statements on
each ([wide.txt](memory/wide.txt)).

- The base fails 23 of the 50 statements with an allocation past 1 GB,
  `XX000`: the wrapper's rows and `ANALYZE` on every file, and the
  batches' values on the three files of 17 MiB. The end fails none.
- Where the base reads, the end's peak is the base's within 1 MiB.
- The wrapper's rows take up to 8267 MiB: a window of 1024 values of
  4 MiB, once as the reader holds them and once as PostgreSQL's values.
  Bounding that is the second pull request's work.
- `ANALYZE` takes 622 to 2227 MiB: its sample, 256 MiB by estimate, and
  what the reader holds of the window it reads.

### ClickBench's sparse queries

Q21 to Q24 over `hits.parquet`, Tessera off and on
([hits.txt](memory/hits.txt)): 31 to 208 MiB on both sides. Q23 with
Tessera on took 207 MiB at the base and 174 at the end, one reading
each.

## The files

- [runs.txt](clickbench/runs.txt) and
  [runs-again.txt](clickbench/runs-again.txt): every run of the counts
  in order, with its id under `target/bench-runs/`.
- [readings.txt](clickbench/readings.txt) and
  [readings-again.txt](clickbench/readings-again.txt): every reading of
  every run.
- [pg_settings.txt](clickbench/pg_settings.txt): the server's settings.
- [source-base.txt](clickbench/source-base.txt),
  [source-end.txt](clickbench/source-end.txt): the hashes of the
  libraries.
