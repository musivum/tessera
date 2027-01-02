# Tessera's reader of Parquet against Apache's, 2027-01-02

**Stopped at the pilot.** Decompressing by the same crate, Tessera's
reader takes more cycles than Apache's in each of the seven queries:
1.295 times as many, the geometric mean over ClickBench's Q22, Q23 and
Q24. The full count was worth a run below 1.00. It was not run, so this
is no "no" by the mark, and it holds for Apple silicon, one file and one
writer alone.

With Tessera's own decoder of Snappy the order turns around, and a
count made after the pilot shows it. Tessera's reader then takes fewer
cycles than Apache's recipe over those three queries; and the recipe over
Tessera's pages, decompressed by that decoder, takes 0.760 of Tessera's
reader and 0.636 of the recipe alone. See "The recipe over Tessera's
pages".

The run is the pilot of the OpenSpec change
`parquet-reader-against-apache`. It asks whether a program in Rust that
has a file, a list of columns and a list of clauses gets the rows that
pass for fewer cycles from Tessera's reader than from the reader of
Arrow arrays of Apache's crate `parquet`, set up as well as it can be.
The mark for a "yes" was 0.90.

- **Tessera** at `9e74f26a`, and at `3808028d` for the recipe over
  Tessera's pages, release builds, `parquet` 60.3.0, with no
  PostgreSQL. The branch may move onto a later `main`, and its commits
  then have other ids there.
- **Data**: ClickBench's `hits.parquet`, 99,997,497 rows in 226 groups,
  14.8 GB, compressed with Snappy, in the system's cache of files.
  Nothing was read from a disk but in the later count: four readings of
  Q24 read 3 to 34 MB there, B's two the most. Its three ratios of D to
  B, two of them so touched, lie within 0.01.
- **Machine**: Apple M5 Pro, 18 cores, 64 GB, macOS, on mains. Three
  other sessions of the machine agreed to the window. A fourth ran
  builds for 24 seconds within it, while the rows of Q24 were compared
  and nothing was counted. All four agreed to the later window, and none
  said that it ran in it. The load of the machine at the start was 1.68
  for the finalists and 4.59 for the later count.
- **Measure**: the cycles of the process, in the program and in the
  kernel, one thread.
- **Time**: the finalists' step counted for five and a half minutes, past
  the five a run may take. No process of it took more than two.

The sides, as the command names them: A is Apache's reader, C Tessera's
decompressing by the crate `snap`, as A does. B is Tessera's with its
own decoder of Snappy, as Tessera's scans run it, but for one thing: the
tool reads the wanted columns by windows of 8,192 rows, and a scan by
windows of 1,024. That favours C and B over numbers. The mark was for C,
so B is counted after the pilot, beside D, the recipe over Tessera's
pages.

The finalists' text ends with a line on "the gate". The command printed
it at `9e74f26a`, when it had a full count behind a mark of 1.00. That
count was taken out of the command, unused, and the line with it.

## The rows

Every way checked gives the rows of a reference that reads each column
whole: 1,493 sides on the 24 groups of the pilot, and on the whole file
the four finalists of each query with B and D. The pilot counted 56 ways
more, which vary the fastest way of a kind, where the check had varied
the first. Of these only the finalists were compared. The command now
compares such ways before it counts them.

## The choice

`cargo clickbench readers --pilot`, 24 groups of 10.2 million rows:
[what was chosen](pilot/readers.txt), and
[every side with its cycles](pilot/sides.txt), by
[sides.py](sides.py) from [every reading](pilot/readers.json). What it
shows of Apache's reader:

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

Expected before the count: 0.95 to 1.15 over Q22 to Q24, and about 1.5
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

## The recipe over Tessera's pages

`--mixed`, the whole file, three processes a query, each in another
order: [the ratios](mixed/readers.txt), [every
reading](mixed/readers.json). The recipe is the one the pilot chose for
the query, and so is the order of the clauses of B.

| Query | B, G cycles | recipe | D | D/recipe | D/B | recipe/B |
|---|---:|---:|---:|---:|---:|---:|
| Q22 | 13.98 | 18.40 | 10.94 | 0.594 | 0.782 | 1.315 |
| Q23 | 23.17 | 23.30 | 14.79 | 0.635 | 0.639 | 1.006 |
| Q24 | 37.22 | 47.98 | 32.63 | 0.682 | 0.880 | 1.286 |
| Q3 | 0.61 | 0.66 | 0.58 | 0.868 | 0.943 | 1.087 |
| Q8 | 0.55 | 0.33 | 0.33 | 1.012 | 0.607 | 0.600 |
| Q28 | 15.25 | 14.90 | 8.30 | 0.557 | 0.544 | 0.977 |
| Q39 | 0.097 | 0.138 | 0.080 | 0.580 | 0.823 | 1.423 |
| Q22 to Q24 | | | | 0.636 | 0.760 | 1.193 |
| all seven | | | | 0.688 | 0.732 | 1.064 |

The last two rows are geometric means. Two rules were written before
the count, one for the decoder and one for the recipe:

- **The decoder stays.** D takes 0.636 of the recipe's cycles, where the
  rule asks for 0.90, and no query more than 1.02. The nearest is Q8, a
  third of a billion cycles, whose three ratios are 1.00 to 1.06.
- **The recipe is worth a proposal.** D takes 0.732 of B's cycles over
  the seven, where the rule asks for at most 1.00, and no query takes
  more.

Expected was 0.70 to 0.80 of the recipe over the three queries: the
decoder gives more. Without it the recipe would make Q22 and Q24 about
30 per cent dearer than they are.

**Memory.** Each side alone, in MiB, the command's own 40 or so in the
last two:

| Query | B | recipe | D |
|---|---:|---:|---:|
| Q22 | 77 | 296 | 329 |
| Q23 | 190 | 248 | 248 |
| Q24 | 405 | 419 | 462 |
| Q28 | 39 | 360 | 360 |

The recipe keeps a clause's column for a whole group. By the file's
footer a chunk of `URL` decompresses to 29 MiB in the middle group and
to 146 in the largest, so Q28, which keeps nearly all of it, holds
hundreds. 18 groups of the 226 pass 64 MiB. A scan of PostgreSQL has to
bound this.

## What it does not say

- Linux on x86-64, Tessera's target, is not counted.
- One file of one writer: no index of pages, Snappy, no nested column.
- Q22, Q23 and Q24 are alike, a pattern over `URL` or `Title` that
  leaves few rows, and are no three proofs.
