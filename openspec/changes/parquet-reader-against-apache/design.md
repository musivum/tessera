# Design

## Context

The words used below:

- A **group** is a group of rows, the part of a Parquet file that holds
  some hundred thousand rows. In it each column is a **chunk** of its
  own, cut into **pages**, the pieces that are compressed. The
  **footer**, at the end of the file, describes the groups.
- A **clause** is one condition of a `WHERE`.
- A **view** is a string kept as its length and its place, so that its
  bytes stay in the page and are not copied. A chunk may also be stored
  through a **dictionary**, a list of its distinct strings, with a small
  number for each row.
- The rows to read are a list of **runs**, so many to skip and so many
  to take, or a **mask**, a bit for each row.
- A **window** is as many rows as our reader asks of a column at once.
- **ClickBench** is a public benchmark of 43 queries over one table of
  105 columns and 100 million rows, here one Parquet file of 14.8 GB and
  226 groups, compressed with Snappy.

Both readers compared decode pages by Apache's crate `parquet`. Ours is
built over its lower parts and decides by itself what to read and when;
the other is the crate's own reader of Arrow arrays. In ClickBench's
Q22, for one, each first reads `SearchPhrase` and `URL`, finds the few
rows where the one is not empty and the other holds `google`, and gives
both columns of those rows.

Apache's crate decompresses Snappy by the crate `snap`. Our reader has a
decoder of its own, `tessera_parquet::snappy`, which takes about half of
`snap`'s cycles on pages of strings.

What the code of version 60.3 says before any count:

1. Our reader drops what it read of a clause's column. A column that the
   query also wants is read again for the rows left, and every page that
   holds a row left is decompressed again. In ClickBench's Q28 that is
   nearly all of `URL`, 2.65 GB compressed.
2. Apache's crate can read such a column once. Its push decoder, which
   the caller feeds with the file's bytes, keeps the clauses' columns in
   a cache; or the clauses are checked after the read.
3. That cache holds 100 MB a group by default and refuses what does not
   fit. Of views of bytes it counts the whole pages behind them, again
   for each batch, so it can fill before a group ends. Left at the
   default, Apache's side could lose by a setting.
4. Apache's crate checks the UTF-8 of a dictionary's strings where the
   file marks the column as text, even if bytes are asked; views of
   bytes it does not check. Our reader removes the mark first. So the
   command removes it for both sides.
5. Groups skipped by a dictionary have it decompressed by our decoder,
   whichever side asks. So the switch to `snap` reaches that read too.
6. Our reader checks the clauses in the order of the numbers its caller
   gives the columns. Tessera's node gives them the table's order,
   whatever the clauses cost.
7. Our reader makes the crate skip rows by runs, never by a mask. The
   entry it calls takes no such choice, so the reader leans on the
   crate's own rule, which takes runs where they are 32 rows long on
   average: it adds a long skip at the end of the list, which the crate
   counts and then cuts off. This was fitted to version 58 and works
   still.
8. The crate reads a dictionary only when a page needs it, where the
   rows before were skipped. Our readers of pages do not pass this on,
   so ours reads every dictionary. It matters only in a chunk whose
   pages read are all stored without it.

## Goals / Non-Goals

**Goals:**

- One answer. A program in Rust has a file, a list of columns and a list
  of clauses, and wants Arrow arrays of the rows that pass. How many
  cycles does our reader take over Apache's crate, set up as well as it
  can be?
- The answer decides one thing: whether a second database tries the
  reader. Without a "yes" the reader stays inside Tessera.
- A rule set before the count, which the count alone applies.

**Non-Goals:**

- Our reader is not made faster here. What the count finds is an entry
  of its own.
- Our decoder of Snappy is not judged. It can be offered to Apache
  whatever the answer.
- The price of an index repeated many times in a dictionary's column
  belongs to the roadmap's `parquet-dictionary-clauses`.

## Decisions

### Both readers on one version, the newest

Tessera moves to `parquet` 60.3 first. Refused: a count against 58.4,
and two versions in one program, where each side would bring Arrow
arrays of its own and no check could be shared.

### One command, no PostgreSQL

`cargo clickbench readers` stands beside `decoders`. One thread. There
are three sides:

- **A**, Apache's crate, set up in its best way for each query.
- **C**, our reader, decompressing by `snap` as A does. C against A is
  judged, since only the reader differs.
- **B**, our reader as Tessera runs it, with its own decoder. It is
  reported, so that the two gains are seen apart.

All get the file open, its footer parsed before the count, the wanted
columns and the clauses, and read the file by the same calls. Each gives
arrays of Arrow, the layout of columns in memory that both readers make,
with the rows that pass, in batches of at most 8,192 rows. Nothing is
converted to make the arrays of two sides alike.

```text
   footer, parsed before the count
      |
      v
   groups left by the footer and the dictionaries   one rule, shared
      |
      +--> A  Apache's crate, its best way for the query
      +--> C  our reader, decompressing by `snap`        judged: C / A
      +--> B  our reader as it is                        reported
      |
      v
   Arrow arrays of the rows that pass, as each side makes them
```

Counted: the skipping of groups, the clauses, the reading and the
decoding. Not counted: the footer, grouping and sorting.

Shared by both: the test of a clause on an array, the rule that skips a
group, no check of UTF-8, and strings as views or through a dictionary,
chosen for each group and column. Ours checks the clauses in windows of
1,024 rows, as Tessera's node does, and reads the wanted columns in
windows of 8,192.

Refused: batches joined to one size on both sides, since the joining
would be counted for the side that needs it and no caller asks for it.
The lengths of the batches are reported instead.

### The queries

- **Q22**: `URL LIKE` and `SearchPhrase <> ''`; wants `SearchPhrase`
  and `URL`.
- **Q23**: `Title LIKE`, `URL NOT LIKE` and `SearchPhrase <> ''`; wants
  `SearchPhrase`, `URL`, `Title` and `UserID`.
- **Q24**: `URL LIKE`; wants all 105 columns.
- **Q3**: no clause; wants `AdvEngineID` and `ResolutionWidth`.
- **Q8**: `AdvEngineID <> 0`; wants `AdvEngineID`.
- **Q28**: `URL <> ''`; wants `CounterID` and `URL`.
- **Q39**: six clauses over numbers and dates; wants `URL`.

Q22 to Q24 are judged for a gain, since their clauses over strings leave
few rows. The others may lose 5 per cent at most. Q3 is the control: no
clause, the same decoding, so the two should tie.

Before any count each side's rows are compared with a reference, which
reads every column whole, skips nothing and tests the clauses by plain
Rust written for it: the place of each row in the file, its `NULL`s and
its values.

### Apache's side at its best

The choice favours Apache on purpose: a gain over a poor setting is no
gain. Where the clauses are checked, the cache and the size of a batch
act on each other, so these three are crossed. The rest is changed one
at a time.

- The plain reader a group at a time, with strings as views or through a
  dictionary for each group; and over all groups at once, with views
  alone, since one reader has one schema. The push decoder with no cache
  and with one without a bound.
- The clauses as a filter, in each order; the clauses of one column as a
  filter and the others after the read; all after the read. The clauses
  of one column are always one filter: the push decoder joins them by
  itself, and the plain reader would else read the column for each.
- The list of rows as the crate chooses, as runs, as a mask.
- Batches of 1,024 and 8,192 rows.
- **The short recipe**, at most 150 lines over Apache's public API. Each
  clause's column is read by a reader of its own for the rows left so
  far. A `RowSelection`, the crate's list of rows, is built of the
  answers and joined by `and_then`. The wanted columns are read with it,
  and a clause's arrays are filtered and kept where they are wanted. It
  holds no reader of pages of its own, no scheduling of windows, no
  choice between a mask and runs but the crate's.

The recipe counts as Apache's side. What it reaches, any caller reaches
in a day without a crate of ours.

C gets the same search over the orders of the clauses, by the numbers of
the columns; the command checks that the order of reading has changed. B
takes C's order, so that the two differ in the decoder alone.

### The pilot and its gate

The pilot runs on 24 groups picked by a rule written in the command:
groups whose `URL`, `Title` or `SearchPhrase` is wholly in a dictionary,
groups that hold the site Q39 asks for, by its `CounterID`, and others
spread over the file. Such a sample is good for choosing and not for
judging. It chooses for each query the order of the clauses of both
sides, and Apache's best way of each kind: the plain reader, the push
decoder and the recipe. These are then counted on the whole file, three
processes each, and the best of Apache's three is frozen for the query.
The best is always the one of the fewest cycles by the median of its
processes, and of two that tie, the one first in the command's list.

C is counted in the same three processes, each of which gives the ratio
of C to the way frozen. Where the geometric mean of C/A over Q22, Q23
and Q24, each query by the median of its processes, is then 1.00 or
more, the full count is not run. The record says "stopped at the pilot",
not "no", and names what can be mended: the second read of a column (1),
the runs instead of a mask (7) and the dictionaries (8). The maintainer
then decides whether to mend them, for Tessera's own sake too, and run
the plan again. Refused: mending them first, before anyone knows what
they cost.

### The count

- The measure is the cycles of the process, in the program and in the
  kernel, from macOS's `proc_pid_rusage`, as every count of ClickBench;
  it needs no root. Instructions, seconds, the kernel's time, the bytes
  read and the peak of memory stand beside.
- The unit is a process. One process takes one query: each side once to
  warm up, then each side once, in one of the six orders of A, B and C.
  Twelve processes a query, each order twice. The result of a process is
  the ratio C/A: 0.90 is a tenth fewer cycles than Apache's.
- A round is the seven queries: 84 processes, each under a minute. Two
  rounds, hours apart, each judged by itself.
- The ratio of a query is the median of its processes, and that of a
  round the geometric mean of the medians of Q22, Q23 and Q24. The
  median of an even number is the mean of the two in the middle.
- The interval: 10,000 times the processes of each query are drawn again
  with repetition, by themselves and two of each order, by a generator
  whose seed is written in the command, and the medians and the mean are
  computed anew. In the sorted results the interval runs from the 251st
  to the 9,750th.

### The mark

- **Yes**: in both rounds the upper end of the interval of C/A is at
  most 0.90 for the geometric mean over Q22, Q23 and Q24, and at most
  1.05 for each of the seven queries.
- **No**: one of these bounds is passed in both rounds by the lower end
  of its interval: 0.90 by the mean, or 1.05 by one and the same query.
- **Undecided**: neither. It takes no step: the reader stays inside
  Tessera, and no third round is made.
- Where Q3's ratio is more than 3 per cent from 1 in a round, nothing is
  judged until the cause is found. A fault of the command is mended and
  the round is run again. A cost of a reader itself, as ours checks the
  file after its reads, stays in its ratios, and the record names it.

Written before the count: C/A is 0.95 to 1.15 over Q22 to Q24, for the
second read; Q28's is about 1.5; B/A is 0.1 to 0.2 lower than C/A. So no
"yes" is expected of today's reader: the pilot stops the count, or Q28
alone makes it a "no".

### The recipe over Tessera's pages

The pilot stopped the count, and the maintainer decided that the layer
of Tessera's reader above Apache's crate gives way to the recipe. One
part is left to decide: the decoder of Snappy, which the pilot kept out
on purpose. So a last count puts it under the recipe.

Apache's builder makes a page's decoder from the chunk's compression and
takes no other. The crate's lower entry,
`ParquetRecordBatchReader::try_new_with_row_groups`, reads the pages a
caller gives, and Tessera's reader uses it already. The recipe needs no
filter of the builder's, so it reads through that entry as well.

Three sides over the whole file, three processes a query, each in
another order: B, Tessera's reader with its own decoder; the recipe; and
D, the recipe over Tessera's pages with that decoder. The orders of the
clauses and the recipe's settings are the pilot's. Each side then runs
alone for its peak of memory.

Written before the count:

- **The decoder stays** where D takes at most 0.90 of the recipe's
  cycles, the geometric mean over Q22, Q23 and Q24, and at most 1.02 in
  each of the seven queries. Else it goes, and with it the pages that
  Tessera's reader gives.
- **The recipe is worth a proposal** where the one of the two that stays
  takes no more cycles than B, by the mean over the seven, and at most
  1.05 in each. Else the proposal names what a query loses.
- Expected: D over the recipe 0.70 to 0.80 in the three queries and 0.97
  to 1.00 in Q3 and Q8; D over B about 0.8 in Q22 and Q24, 0.6 in Q23
  and 0.55 in Q8 and Q28.

### What the version changes in the writer

The crate 60.3 writes the total order of IEEE 754 for a column of floats
and has no setting against it. In that order `NaN` has a place, so a
chunk of only `NaN` gets it as both bounds, with a count of them. The
two ways weighed: take it, which is the format's newer rule; or stay on
58.4, which keeps the old files and the old reader. The first is
taken. Tessera's own reader uses no bounds of floats, so its skipping
does not change.

The bound of 32,768 groups was the crate's and is now the writer's. It
counts the groups a portion would make before it writes the portion.

## Risks / Trade-offs

- [The answer holds for Apple silicon, and Tessera's target is Linux on
  x86-64] → The record says so in its first sentence; the count there
  goes with the roadmap's `snappy-on-x86`.
- [One file of one writer: no index of pages, Snappy, no nested column]
  → The same.
- [Q22 to Q24 are alike: a pattern over `URL` or `Title`, few rows left]
  → The record does not call them three proofs.
- [Another database, by the format's rule, leaves the bounds of floats
  in Tessera's files unused until it knows the order] → The values are
  the same; only its skipping is lost.
- [One that ignores the order reads `NaN` as the bounds of a chunk of
  only `NaN`, where it had none] → Tried with DuckDB 2.0.0 and 1.4.3: a
  file with such a chunk and with one of numbers and `NaN`, written by
  both versions and read by ten clauses. No answer got worse. DuckDB
  2.0.0 now finds the `NaN` beside numbers, which it misses in the file
  of 58.4, and 1.4.3 misses them in both. Spark is not tried.
- [The footer's older pair of bounds, `min` and `max`, stays empty for a
  column of floats] → A reader that knows only these skips less; the
  newer pair is written as before.
- [Old results of ClickBench no longer hold on the new version] → Task
  1.3 counts every query against the base.

## Files

- `tools/tessera-clickbench/src/`: the command.
- `crates/tessera-parquet/src/pages.rs`: where a page's decoder is
  chosen.
- `crates/tessera-parquet/src/write.rs`, `write/merge.rs`: the writer on
  the new version.
