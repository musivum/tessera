# Tessera's reader of Parquet against Apache's, 2027-01-02

**Stopped at the pilot.** Decompressing by the same crate, Tessera's
reader takes more cycles than Apache's in each of the seven queries:
1.295 times as many, the geometric mean over ClickBench's Q22, Q23 and
Q24. The full count was worth a run below 1.00. It was not run, so this
is no "no" by the mark, and it holds for Apple silicon, one file and one
writer alone.

The run is the pilot of the OpenSpec change
`parquet-reader-against-apache`. It asks whether a program in Rust that
has a file, a list of columns and a list of clauses gets the rows that
pass for fewer cycles from Tessera's reader than from the reader of
Arrow arrays of Apache's crate `parquet`, set up as well as it can be.
The mark for a "yes" was 0.90.

- **Tessera** at `9e74f26a`, release build, `parquet` 60.3.0, with no
  PostgreSQL. The branch may move onto a later `main`, and its commits
  then have other ids there.
- **Data**: ClickBench's `hits.parquet`, 99,997,497 rows in 226 groups,
  14.8 GB, compressed with Snappy, in the system's cache of files:
  nothing was read from a disk.
- **Machine**: Apple M5 Pro, 18 cores, 64 GB, macOS, on mains. Three
  other sessions of the machine agreed to the window. A fourth ran
  builds for 24 seconds within it, while the rows of Q24 were compared
  and nothing was counted.
- **Measure**: the cycles of the process, in the program and in the
  kernel, one thread.

The sides, as the command names them: A is Apache's reader, C Tessera's
decompressing by the crate `snap`, as A does. B, Tessera's with its own
decoder of Snappy, had its rows compared and was not counted: the gate
judges C.

## The rows

Every way of every side gives the rows of a reference that reads each
column whole: 1,493 sides on the 24 groups of the pilot, and five a
query on the whole file.

## The choice

`cargo clickbench readers --pilot`, 24 groups of 10.2 million rows:
[what was chosen](pilot/readers.txt), and
[every side with its cycles](pilot/sides.txt), by
[sides.py](sides.py). What it shows of Apache's reader:

- The cheap clause first is best: `SearchPhrase <> ''` before the
  patterns over `URL` and `Title`.
- The cache of the push decoder, and the recipe, which keeps the arrays
  it read, pay where a clause's column is wanted too. The push decoder
  takes 0.90 of its cycles with the cache in Q22, 0.70 in Q23 and 0.87
  in Q24.
- In Q28, where nearly every row passes, the clause is best checked
  after the read. A filter with no cache reads `URL` twice and takes 1.9
  times the cycles.
- Batches of 1,024 rows cost 1.2 to 1.3 times the cycles in Q3 and Q8,
  over numbers, and nearly nothing over strings.
- The crate's own choice between runs and a mask is the best or near it.
  Runs alone cost up to 1.05 in Q22 and 1.08 in Q39; a mask alone 1.2 to
  1.5 in Q23 and Q24.
- Q8 takes 30 million cycles here, and the same work read twice differs
  by up to a tenth. Its choice is the least sure.

## The finalists

`--finalists`, the whole file, three processes a query, each in another
order: [the ratios](finalists/readers.txt), [every
side](finalists/sides.txt), [every reading](finalists/readers.json).

| Query | Apache's best | C, G cycles | A | C/A | instructions |
|---|---|---:|---:|---:|---:|
| Q22 | recipe | 22.23 | 18.55 | 1.198 | 1.383 |
| Q23 | recipe | 36.69 | 23.54 | 1.560 | 1.615 |
| Q24 | recipe | 55.72 | 47.93 | 1.162 | 1.167 |
| Q3 | plain, all groups | 0.70 | 0.66 | 1.053 | 1.106 |
| Q8 | push, cache | 0.55 | 0.31 | 1.729 | 1.765 |
| Q28 | plain, all groups | 28.80 | 14.83 | 1.946 | 1.855 |
| Q39 | plain | 0.155 | 0.138 | 1.124 | 1.324 |

C/A is the median of the three processes, which lie within 0.01 of each
other but for Q8's, 1.70 to 1.82. The columns of cycles and instructions
are medians of each side by itself.

Written before the count: 0.95 to 1.15 over Q22 to Q24, and about 1.5
in Q28. Both were too kind to Tessera's reader.

## What can be mended

- **The second read of a column** is most of it. Tessera's reader drops
  what it read of a clause's column, and reads the column again for the
  rows left. Apache's plain reader with a filter does the same. Over the
  recipe, which reads it once, that plain reader takes 1.13 in Q22, 1.47
  in Q23 and 1.14 in Q24, and Tessera's 1.06, 1.06 and 1.02 over that
  plain reader. Were Tessera's reader to save by one read what the push
  decoder saves by its cache, C/A would be about 1.06 over the three
  queries. That is an estimate from Apache's side, not a count.
- **What is left**, 1.02 to 1.06 over the plain reader and 1.05 in Q3,
  where no clause is checked. It is more than the 3 per cent the two
  should tie within, so a full count would have had to find its cause
  first. It was not looked for.
- **Runs where the crate would take a mask**, as Tessera's reader always
  takes runs. By Apache's side this is up to 5 per cent in Q22 and 8 in
  Q39, and 2 or less in Q23 and Q24.
- **Dictionaries read where no page needs them** were not counted apart.

Tessera itself pays for the second read in its scans as well. With its
own decoder, which takes about half of `snap`'s cycles over strings, it
should pay less than here; how much is not counted.

## What it does not say

- Linux on x86-64, Tessera's target, is not counted.
- One file of one writer: no index of pages, Snappy, no nested column.
- Q22, Q23 and Q24 are alike, a pattern over `URL` or `Title` that
  leaves few rows, and are no three proofs.
