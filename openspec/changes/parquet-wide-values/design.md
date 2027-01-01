## Context

The memory of a scan of a Parquet file follows a count of rows, not
their bytes: wide values make it fail or grow without a bound. This is
how the reading holds memory today, in the terms of the part's design,
`openspec/specs/parquet-fdw/design.md`:

- A **group of rows** is a part of a Parquet file with a **column
  chunk** of each column. A **window** is 1024 rows of a group: the
  constant `PARQUET_WINDOW_ROWS` of the module's header. A
  **selection** is a bit for each row of the group, set for the rows a
  query reads.
- The reader of groups (`crates/tessera-parquet/src/group.rs`) keeps a
  column reader for each column asked. A column reader builds the
  `parquet` crate's record batch reader with a **batch** of 1024 rows:
  each call of the crate's reader returns up to 1024 selected rows. The
  column reader reads a window's selected rows at once into one array,
  and keeps the rows a call gave past the window as a slice for the
  next.
- A chunk read plain is an array of **views**: a value's length and its
  place in a buffer, the buffers being the decompressed pages
  themselves, so that a view keeps its page alive. A chunk read through
  its **dictionary**, the list of its distinct values, holds the
  dictionary and a key of 4 bytes for each row. A chunk read plain
  whose footer lists `DELTA_BYTE_ARRAY`, an encoding that stores each
  value as the length of the start it shares with the value before and
  the rest, is read with 64-bit offsets: the crate rebuilds its values
  whole, a call at a time.
- The pass over the clauses (`group/pass.rs`) reads a clause's column a
  window a step.
- The node (`parquet/node.c`) cuts batches of up to 64 selected rows of
  one window. A consumer asks a column of a batch in one of two forms.
  As PostgreSQL's values: the reader sizes the rows asked, checking
  their text, and writes them into one arena, one `palloc`. Or as
  bytes, `tess_parquet_group_bytes`: each row's bytes in place in the
  reader's arrays, with one hold of them and one dictionary for the
  call, which grouping, sorting and the kernels of strings ask for. The
  wrapper's rows (`scan.c`) and `ANALYZE` (`analyze.c`) make values,
  for a window's rows at once.
- `ANALYZE` keeps up to the statistics target's rows as heap tuples of
  whole values.

So the memory a scan holds is a count of rows times their width, and
nothing bounds the width.

## Goals / Non-Goals

**Goals:**

- No error of an allocation's size for values within PostgreSQL's
  limit, on every path: rows, batches, parallel, `ANALYZE`.
- Memory of a scan that follows bytes for chunks whose values are of
  like width, with the cases it does not bound named.
- No query of ClickBench takes more than 2 per cent more cycles than
  before. Its data is narrow, and keeps reads of 1024 rows and batches
  of 64.

**Non-Goals:**

- Files whose sizes and counts ask for memory their bytes do not hold:
  the change `parquet-declared-sizes`.
- A bound for every file; see "What we do not do".
- Reading a value in parts. PostgreSQL gives a foreign table's value
  whole; a value past its limit raises an error, as now.
- Accounting Rust's memory in PostgreSQL's memory contexts. Rust aborts
  when an allocation fails, and the crate's allocations cannot fail
  softly; the bound comes from how many rows the reader asks the crate
  for at once.
- A setting for the limits. Constants first; a setting only if a
  measurement shows a need.
- Windows of another size. The C side and the pass keep windows of 1024
  rows; reads and batches inside them shrink.

## The whole

```
 read budget, 128 MiB
   │
   ├─► a column reader's call of the crate:
   │     rows = clamp(share / read width, 1, 1024)
   │     share = budget / the columns the scan reads
   │     read width: fixed width, footer, a key, or measured
   │
   └─► a batch's rows = clamp(budget / sum of value widths, 1, 64)
         value width: fixed width, footer, a dictionary's mean
         entry from its page's header, or measured
         │
         ├─► node: a batch inside a window, values or bytes
         ├─► wrapper's rows: a batch's rows of strings at a time
         └─► ANALYZE: n = 0 without rows or columns, else
               min(rows, target, max(1, 256 MiB / estimated row)),
               drawn once; a batch's rows of strings at a time
         each: strings ─► arenas, each within one allocation
 a width divides as one byte at least; a chunk of unknown width is read
 a row at a time until a value gives it
```

The first pull request makes strings in pieces and the sample; the
second the reads and the batches by bytes.

## Decisions

### 1. Strings in pieces

**Was:** one `palloc` for the strings of a column of a batch, and of a
window in the wrapper's rows and in `ANALYZE`.

**Will be:** the C side sizes the rows asked as now, through
`tess_parquet_group_text_size`, which checks the text of those rows and
no other. Where the size fits one allocation, nothing else changes.
Where it does not, the C side takes each row's count of bytes from the
bytes form, `tess_parquet_group_bytes`, frees its hold, and cuts the
rows asked, in their order, into runs: a row joins the run while the
run's bytes, each row counted at its bytes and 7 more, fit one
allocation, and a row alone always makes a run. For each run it sizes
the run's rows through the mask of rows needed, allocates an arena of
that size and writes the run. A row counted at its bytes and 7 more is
a bound: a value takes a header of 4 bytes, aligned to 4, or of one
byte, so a run never asks more than its bound; a row alone, at the
start of its arena, takes its bytes and its header, which a value
within PostgreSQL's limit fits. One function of the C side does this
for the node, the wrapper's rows and `ANALYZE`.

The entries need no change: the mask of rows needed already sizes and
writes any subset of the rows asked, leaving the others as they were,
and any call on the column drops the text sized before, so each run is
sized and written in turn. The first row that fails its check fails in
the sizing of the whole ask, before any cut, so the errors are those of
today. The comment of the text entries in the reader's header gains
the bound of 7 bytes. The check of a batch made again, built only with
assertions, already allocates past the limit and stays as it is.

Pieces hold the same bytes as one allocation would: until the second
pull request, the wrapper's rows over the 4 MiB file make a window's
4 GiB of strings, where today they raise an error, and `ANALYZE`,
whose sample decision 2 bounds, about 252 MiB; the second pull request
bounds the wrapper's rows by bytes.

Refused: **an allocation past PostgreSQL's limit, `MCXT_ALLOC_HUGE`.**
It holds the same memory and needs less code, but only values of
gigabytes would show it, which the suites cannot make; pieces show
under a limit the suites lower. **Two new entries, a row's bytes and a
run's sizing.** The bytes form and the mask of rows needed give the
same.

### 2. The sample of ANALYZE by an estimate of bytes

**Was:** up to the target's rows, each whole; none where the table
reads no column.

**Will be:** the count of rows is chosen once, before any row is drawn:

```
n = 0          where the files hold no row or the table reads no column
n = min(rows, target, max(1, floor(256 MiB / estimated row)))
```

A row's estimated bytes are the sum, over the columns the table reads,
of each column's bytes over the files' rows, and a tuple's overhead:
the header of its management, its header with the bitmap of `NULL`
values, aligned, and 4 bytes for each column of strings. A column's
bytes are summed over its chunks, each chunk the larger of its
decompressed bytes and, where its footer gives it, the bytes of its
strings before encoding. The sums are numbers of double precision, as
the planner's are, and the count of rows rounds down. The reader gives
each column's sum, through its information, beside the compressed bytes
the costs use, which stay as they are; the files' check gives the sums
to `ANALYZE` as it gives them to the planner.

The rows are drawn at random as now, with `n` everywhere the target was
used: whether to draw, the draw, and the walk of the groups, so that
within one sampling of the files each row is as likely as another. A
sample of fewer rows than the files' groups cannot hold a row of each;
the scenario "Rows from the files" of the part's spec samples narrow
rows, whose count is the target's. Before a sampled row is formed into a
tuple, the tuple's size is computed as `heap_form_tuple` computes it,
the header of the tuple's management and its alignment with it; past one
allocation the row raises the error the spec gives.

256 MiB is near what the core's own sample of a heap table holds:
30 000 rows of up to 8 kB, since longer values are kept apart.

The estimate is a mean. Where the values of a column are of unlike
widths, where a dictionary or values rebuilt from shared starts hide
their width from a footer that does not give the bytes before encoding,
or where `n` is one, the sample takes more than 256 MiB: up to the
target's rows of their true width, as today.

Refused: **a sample drawn again with fewer rows when the rows drawn
pass a limit.** Whether a sample is drawn again would depend on the
rows in it: a set of rows that holds several wide ones would be
refused more often, and each wide row would be less likely to be
sampled than a narrow one. **Cutting a wide value to its first
kilobyte.** The core adds each value's length to the column's average
width before it sets the value aside as too wide, so the width would
be wrong; extended statistics on an expression such as
`octet_length(b)` would see the cut value; a string cut inside a
character would be invalid. **Two sums over all chunks, decompressed
and before encoding, compared once.** Where some chunks give the bytes
before encoding and others do not, the larger of two sums is not the
sum of each chunk's larger.

### 3. Limits the suites lower

The suites cannot make values of a gigabyte. The C side keeps its
limits in one structure: the size of one allocation for the arenas of
strings, the size of one allocation for a sampled tuple, the bytes of
a sample, and the read budget. A scan and `ANALYZE` pass the structure
to an injection point, `tessera-parquet-limits`, as they begin, in
every participant of a parallel scan; the test module's callback
lowers its fields, each apart; the second pull request adds the read
budget to it, which reaches the reader as an argument of a group's
reading. A cut of strings into runs passes another injection point,
`tessera-parquet-strings-cut`, and a batch cut below its capacity by
bytes a third, `tessera-parquet-batch-cut`; the suites attach both to
notices, so that a result shows the cut was made, in a worker too.

The scenarios that need lowered limits live in a suite of their own,
`parquet_wide`, listed in `test/Makefile`, which stops at its start on
a build without injection points, as the suite `spill_damage` does,
with an expected file for each build; CI builds with them.

Refused: **a setting.** It is a surface of the spec for a need of the
tests alone. **A function of the test module that sets the limits.**
The test module links its own copy of the reader, and a backend's
variable does not reach the parallel workers.

### 4. Widths, and reads by bytes

**Was:** a column reader reads a window's selected rows at once, the
crate's batch 1024 rows, and nothing knows a row's bytes.

**Will be:** each column the scan reads has two widths in a group,
each the bytes of a row, one at least where it divides. Its **read
width** is the bytes a read of the crate holds for a row; its **value
width** is the bytes of a row's value, made into PostgreSQL's or held
in place for the bytes form. They come from the footer, from a
dictionary page's header, or from the reads:

- a type of fixed width: its width, and for its value a `Datum`'s 8
  bytes;
- a fixed length of bytes: that length, both, since the crate keeps a
  slot of that length for a `NULL` value too;
- a chunk of strings whose footer places no dictionary page, read plain
  as views: both its decompressed bytes over the group's rows that are
  not `NULL`: the rows less the `NULL` values its footer counts, or the
  rows its histogram of definition levels gives a value;
- a chunk with a dictionary page whose footer shows every data page
  encoded through it: a key's 4 bytes for its reads, and its
  dictionary's **mean entry** for its values;
- a chunk with a dictionary page that leaves it for plain pages, as its
  footer shows, read as views: both the larger of its decompressed
  bytes over its rows that are not `NULL` and its dictionary's mean
  entry;
- a **measured** chunk, whose footer and headers do not give its width.
  Both widths are the most bytes a row that is not `NULL` took in any
  read of the column in the group. It is one of these:
  - one read with 64-bit offsets, plain with `DELTA_BYTE_ARRAY` in its
    footer, whose values the crate rebuilds from the starts they share.
    It starts unknown; a read gives its width by its offsets.
  - one with a dictionary page whose footer does not say how its data
    pages are encoded, whose keys the crate turns into whole values
    where a page leaves the dictionary, and then packs the values of
    the read into a dictionary of the read's own. It starts at its mean
    entry, or unknown where its dictionary holds no entry or gives no
    mean. A read gives the mean entry of the dictionary it came with,
    the page's or its own.
  - one read as views, of a column marked optional, whose footer counts
    no `NULL` values and gives no histogram of levels: where its values
    lie together, a mean over every row hides their width. It starts
    unknown; a read gives its width by a pass over its views, made for
    such chunks alone.

A dictionary's mean entry is the decompressed size of its page, less the
4 bytes of each entry's length, over its count of entries, no bytes for
none; both are numbers of the page's header. The reader reads the
header, where the footer places the dictionary, when a group's widths
are first asked, for each column of strings the scan reads whose chunk
has a dictionary page: one read of a kilobyte. A header that does not
end within it gives no mean, and its chunk is measured, from an unknown
width. The file is checked for a change after the read, as after any
other. A chunk whose footer counts every row `NULL` has widths of no
bytes and reads no header, but one of a fixed length, which keeps its
length.

A column reader's batch, the selected rows one call of the crate's
reader gives, is as many rows as its **share** of the **read budget**
holds by its read width, one at least and 1024 at most. A **read** is
the array one call gives. The share is the budget, 128 MiB, over the
columns the scan reads, so that a narrow column's reads do not shrink
when a wide column's grow.

A chunk of unknown width is read one row a call from its first read in
a group, whatever row that is, while its reads hold only `NULL` values,
so that its width is known after one value. A measured column's reader
is built anew at the next row with the batch its width gives, and again
whenever a read's width makes that batch smaller; the width only grows
within a group, so the batch only shrinks. Each such reader skips the
values of its page before its first row: the crate does so for
`DELTA_BYTE_ARRAY` through the lengths it decoded when the page started,
and for keys and plain values without decoding. Every other column's
batch is fixed for its group, and its reader is built when it is today.

The column reader keeps the reads that hold the rows of its last ask,
and the array an ask joined from them, until it is asked for other
rows, and the rows a read gave past the window, as it keeps them today.
So an ask whose rows lie in one read kept, or that repeats the last
ask, allocates nothing and never goes behind the reads. An ask of values
whose rows lie in more than one read is joined into one array, as two
reads of a window are joined today; the copy holds the ask's rows, at
most a batch's, which decision 5 bounds, so it stays within Arrow's
limit of 2 GiB for an array of a fixed length. An ask of the bytes form
is not joined: the spec of `string-bytes` promises bytes in place, and
a join would copy those of a fixed length or of 64-bit offsets. Each
row's place points into the read that holds it, the hold keeps every
read the call points into, and the call gives a dictionary's indexes
only where its rows share one dictionary, as those of a chunk read
through its page's dictionary alone do. An ask of rows behind the reads
kept builds a reader of its own for exactly those rows, as an ask of an
earlier window does today. The pass over the clauses keeps its windows:
within a window it asks a clause's column for the window's selected
rows in runs of at most the column's batch, and clears the bits of the
rows of each run that fail; whether it reads a column's every row it
still chooses once a column of a group.

ClickBench's file keeps reads of 1024 rows. Its widest chunk, of
`OriginalURL`, leaves its dictionary in 177 of 226 groups, its footer
giving up to 655 bytes a row and its dictionaries a mean entry of up to
1156 bytes. A query of all its 105 columns gives each a share of 1.2
MiB, 1105 rows of 1156 bytes.

Refused: **windows of the C side cut by bytes.** The C side, the pass
and the node would all follow a window's length, and a window's length,
shared by all columns, would rebuild every column's reader for one wide
column. **A budget per column of its own.** A query that reads many
columns would hold many budgets. **A pass over every read's views or
keys to sum its values' bytes**: a pass over every row of every read, on
every scan, for widths the footer and the headers already give; only a
measured chunk of views takes it. **Every chunk of strings measured.** A
first read of one row and a reader built anew in each group for every
column of strings, where the footer and the dictionary's header give the
width. **A chunk that leaves its dictionary measured.** The same cost
for the columns that leave their dictionaries in most of ClickBench's
groups, `URL`, `Title`, `Referer`, `SearchPhrase` and `OriginalURL`,
where the larger of the two means already bounds values of like width.

### 5. Batches by bytes

**Was:** a batch of the node holds up to 64 selected rows of one
window; the wrapper's rows and `ANALYZE` make a window's strings at
once.

**Will be:** the reader of groups gives the rows a batch may hold,
through a new entry, `tess_parquet_group_batch_rows`: as many as the
read budget holds by the sum of the value widths of the columns the scan
reads, at least 1 and at most 64. The widths are the reader's, so they
hold whichever form a consumer asks, values or bytes: grouping, sorting
and the kernels of strings, which ask for bytes, are bounded as the
making of values is. A chunk whose width is not yet known adds no bytes;
a group's first batch is one row where the scan reads such a chunk, and
the batches stay one row while it has been read in the group and its
reads held only `NULL` values. A scan that reads no column, as a count
of rows, cuts its batches by its capacity alone, without the entry.

The node cuts each batch to the rows the entry gives, inside one
window, as it cuts a batch to its capacity today. The wrapper's rows
and `ANALYZE` make a window's strings that many rows at a time, in a
memory context reset before the next rows are made: the wrapper's slot
points into the current rows, and the executor is done with a slot's
row before it asks for the next; `ANALYZE` forms each sampled row into
a heap tuple, a copy, before the reset. The node keeps each batch's
values in the batch's memory until its consumer releases it, as now.
Tessera's batch parents take batches of fewer than 64 rows, as they
take the last batch of any scan.

So the values made at once on each path take about the read budget for
values of like width. A chunk of unknown width that its consumer first
asks after its group's first batch, as one a filter above the scan
reads only for the rows it keeps, is made in the batch it is first
asked in, cut by the widths known then: up to 64 of its values at once,
in PostgreSQL's memory and in the reads that hold them.

Refused: **batches of 64 rows always.** Values of 17 MiB make 1.06 GiB
a batch, in PostgreSQL's memory. **A group's first batch of one row
always.** A batch more for each group, where the footer and the
headers give every width. **Widths learned from the sizes the text
entries give.** The bytes form makes no text, so a column asked only
for bytes would never have one. **Batches of one row while a chunk of
unknown width is not yet read.** A column a filter above reads only
for the rows it keeps may stay unread through a whole group, every
batch of it one row. **A first value of each chunk of unknown width
read when a group starts.** It decodes a page of a column a query
might never ask for.

### 6. The contract and the forecast

The part's contract gains a rule, a heading of its own under "Rules":

```
### Reads and batches follow the bytes of a row

The reader asks the crate for no more rows a call than a column's part
of a budget of bytes holds by the bytes a read takes for a row, and
gives a batch no more rows than the budget holds by the bytes of a
row's values, one row at least each, the widths as the reader knows
them; the budget and the widths are written in the part's design. A
wide value is a normal input, and the reader's memory is Rust's, which
aborts the process where PostgreSQL would raise an error.
- **Checked by:**
  `crates/tessera-parquet/src/reader/tests.rs::reads_follow_the_bytes_of_a_row`,
  `crates/tessera-parquet/src/group/tests.rs::batches_follow_the_value_widths`
```

The existing rules hold through the change: no Rust frame under an
error, since every allocation of PostgreSQL's comes after the reader
returns; the reader's memory is the query's, since the reader's objects
are owned by the memory contexts that own their scan; no text unchecked,
since the whole ask's sizing checks its rows before any cut; how a group
is read has one owner, since the widths and the rows of reads and
batches are the reader's. The new entry is of the class `constant` with
the accepted bound `A5`, a read of a file, in
`.github/entry-points.txt`: it sums a width for each column, and reads,
once a group, a kilobyte for each column of strings. The entries whose
code changes keep their classes: a group's reading, its values, its
bytes, its selection and the text entries, and a column's information.
Each pull request reviews their bounds, and those of the C side's loops
that call them, where each checks for an interrupt, as the contract of
bounded calls asks.

Each pull request compares what it touched with the forecast, updates
the forecast and says so under "Architecture". The forecast item
"another way the node keeps a batch's values" names the node's batch,
its asks and the entries that write a column's rows, and names the
wrapper as not touched; the item "when a column's reader is built anew,
and what the pass over the clauses reads" names the reader's windows,
the reader of groups and the steps of the pass, and names the node's
batches, the making of values, the wrapper's rows and `ANALYZE` as not
touched; the item "the reader's work for an ask of a column's rows"
names the reader of groups and its C entries. The first pull request
touches the node's making of strings, which the first item names; and,
as deviations, the wrapper's rows and `ANALYZE`, and a column's
information with the files' check, which no item names. The second
touches the reads, the reader of groups and the pass, which the second
item names, and the asks that span reads, which the third names; and, as
deviations against the second, the node's batches, the wrapper's rows,
`ANALYZE` and the page reader, whose reading of a header gives a
dictionary's mean entry. Each pull request records its deviations
against the forecast as the one before it left it. The first deviation
opens the roadmap's entry for simplifying the part. The first pull
request writes the boundary it crossed, the wrapper's rows and
`ANALYZE`, into the forecast's item for the making of strings. Where the
second still crosses it, the entry names both, and the next pull request
on the part, the first of the change `parquet-declared-sizes`, begins
with the diagnosis the rules of the project ask. What is known for it:
the three paths of the C side each repeated how a window's strings are
made, the first pull request gives them one function, and the second
changes that function and the loops that call it. The rows a batch holds
is a new invariant of the reader of groups, which knows the widths; the
C side keeps none.

### 7. What the code of the second pull request settles

The rule of the second pull request is fixed here: reads and batches by
the bytes of a row, the budget, and the cases it does not bound. How a
width is learned for each kind of chunk, decisions 4 and 5, is the best
known design, and reviews of the text kept finding files it missed. So
the pull request starts with the tests that find them, before the code:

- a generator of random files: runs of `NULL` values at random places,
  dictionaries of none, one and many entries, chunks that leave their
  dictionary at a random page, footers with and without the counts of
  `NULL` values, the histograms of levels and the statistics of
  encodings, fixed lengths, `DELTA_BYTE_ARRAY`, one file's values all
  of one width;
- a property over them, random selections and asks: each read and each
  batch holds at most its part of the budget, or one row, but for the
  cases "What we do not do" names, and every row equals the one a read
  row by row gives, in both forms.

What the property finds is an edit of this design in the same pull
request, with the file kept as a test of its own. A finding that needs
another rule, another budget or a new error for a file the format allows
is the maintainer's.

## What we do not do

- **A chunk of unknown width asked late:** up to 64 of its values made
  at once, in PostgreSQL's memory and in the reads that hold them
  (decision 5).
- **A bound for a sparse selection.** A read keeps a page for each
  selected row in a page of its own: 145 pages of ClickBench's widest
  chunk of `OriginalURL`, 184 MiB. Bounding it needs the size of each
  page before the crate reads it. Observed on ClickBench's sparse
  queries; a roadmap entry if it matters.
- **A bound on pages.** The writer chooses a page's size; the crate
  decodes a page whole, and a view keeps it whole. The `parquet`
  crate's writer cuts a page between parts of its write batch, 1024
  values by default, so 1024 values of 1 MiB written in one call make
  one page of a gigabyte. A column holds the page stored, the page
  decompressed, the one before it while the decoder turns to the next,
  and every page the views of its kept reads point into: a read of 127
  values of 1 MiB, eight to a page, keeps 16 pages, its own bytes and
  the rest of the pages at its ends.
- **A dictionary kept twice.** The pass over the clauses keeps a
  column's dictionary for its clauses across groups, beside the one a
  read of the same column holds.
- **The lengths of a delta encoding of strings**, 4 or 8 bytes for each
  value of a page, which the crate decodes when a page starts: a page
  of empty strings takes more for its lengths than for its values.
- **Values of unlike widths in a chunk.** A dictionary whose rows use
  its long entries more than its short ones, and measured values whose
  width grows within a read, give a width below the values' own. A
  read or a batch then holds more bytes than the budget, by the ratio
  of the widths.
- **Rows that take fewer bytes in a chunk than in a read.** A chunk that
  leaves its dictionary counts the rows written through it at their
  keys, and takes the larger of that mean and its dictionary's mean
  entry. Where the dictionary's entries are as wide as the plain values,
  that bounds it: one value of 1 MiB written 15 360 times through the
  dictionary has a mean entry of 1 MiB. Where many narrow entries come
  before wide plain values, both means are narrow, and a read or a batch
  holds more than the budget, by up to the ratio of the chunk's rows to
  its rows written plain: after 15 360 rows of short values, 1024 plain
  ones of 1 MiB have a mean of 64 KiB, and one read takes them all, a
  gigabyte. A chunk whose footer places no dictionary page, though it
  has one, counts its rows the same way.
- **One row past the budget.** A read and a batch hold one row at
  least: a value of a fixed length of 512 MiB takes its length even
  where it is `NULL`.
- **One budget for a query.** Each scan holds a budget, and each
  parallel worker of a scan holds its own.
- **Memory that follows a group's rows:** the selection's bitmap, a bit
  a row, and the crate's runs of selected and skipped rows, 16 bytes a
  run, built from a read to the group's end. Both are bounded by the
  existing limit of a group's rows, below 2^33 rows so that a selection,
  a bit a row, fits one allocation of PostgreSQL's, not by bytes; an
  alternating selection over a group of a billion rows takes gigabytes
  of runs. A roadmap entry.

## Risks / Trade-offs

- [Readers built anew inside a page] → a measured column's reader is
  built anew after its first value and whenever its batch shrinks, each
  time skipping within a page, and decoding its dictionary again where
  it has one; at most 1024 times a group, once for each row its
  batch loses. ClickBench's file has no measured chunk, so the counts
  do not see it; the tests count the rebuilds.
- [A run of `NULL` values first] → a chunk of unknown width reads it a
  row a call, and a batch is one row through it.
- [One wide value fixes a column's reads] → the width of a measured
  column only grows within a group: a value of 128 MiB at row 0 of a
  group of a million rows makes that column's every read one row, a
  million calls of the crate's reader. The next group starts again.
- [A header read for each dictionary] → a read of a kilobyte for each
  column of strings a scan reads, once a group, beside the chunk's own
  reads; the counts measure it.
- [Fewer rows in a sample] → statistics of the narrow columns of a table
  with wide ones come from fewer rows, and a sample smaller than the
  groups cannot hold a row of each. A sample of some of the files' rows
  skips values inside pages, where one of every row skips none; the fix
  of the crate's refused skips goes before this change.
- [A sample larger than its estimate] → named in the spec; at most what
  the target's rows hold, as today.

## Open questions

None. The maintainer decided them, below; what the second pull request
settles in code is decision 7.

## Measurement plan

As `docs/measuring.md` says: release builds installed, PostgreSQL 19,
against the base of the pull request, ClickBench run over the one file
`target/clickbench-one/hits.parquet`, `--files`, in parts of its queries
that each end within five minutes, `--queries` and `--deadline 300`,
after a `cargo clickbench check` of the same file, each run's directory
kept and summed by `cargo clickbench report`.

- **Each commit that changes a path of every scan** (the making of
  strings, the reads, the batches): `cargo run --release -p
  tessera-bench -- --disasm --module parquet --base HEAD^ --candidate
  HEAD`, its difference read and explained, and one round of the
  counts below, base and commit, `--mode on` and `--mode off`, before
  the next commit.
- **Counts at the end of each pull request**: `cargo clickbench run
  --mode on --counters --tries 5 --workers 0 --work-mem 2GB`, and the
  same with `--mode off`, every query, three rounds of the base and
  three of the end, fixed before the first, alternating. A query's
  reading is the median of its three rounds' medians, cycles deciding
  and instructions beside; it passes within 2 per cent of the base's.
  Where a query's rounds spread past a percent, the record gives the
  spread. The hypothesis written before: in the first pull request no
  query moves; in the second, the header of each dictionary of strings
  a query reads, read once a group, moves none by more than half a per
  cent, and nothing else moves.
- **Times**: the same rounds without `--counters`, since the second
  pull request trades calls of the crate for memory.
- **Memory**: an observation, through a tool of its own,
  `tools/tessera-wide`, which the first pull request adds with a test
  and a README. `cargo run --release -p tessera-wide -- run --deadline
  300` installs a release build into the PostgreSQL of `PG_CONFIG`
  through `tessera-pgtool`, of its own worktree or of the one `--source
  <dir>` names, so that the base, which does not have the tool, is
  measured by the same one; starts a cluster of its own, and
  writes files of one group through the generator of
  `tessera-parquet-testing`, some 12 GB under `target/wide-files`: 1100
  rows of 1 MiB and of 4 MiB and 70 rows of 17 MiB, each plain, in
  `DELTA_BYTE_ARRAY`, and through a dictionary of 50 distinct values
  whose page limit the generator raises past them, all with a write
  batch and a page's limit of 8 values, so that every page stays below
  the format's 2 GiB; and 1100 rows of 1 MiB written in one call
  with a write batch of 1100 values, one page of a gigabyte. On each,
  `SELECT sum(length(b))` with Tessera off and on, which takes rows and
  bytes, `SELECT sum(ascii(b))` with Tessera on, which takes a batch's
  values, `SELECT count(*) FROM (SELECT b FROM t GROUP BY b)` with
  Tessera on and sorting off, whose grouping asks for bytes, and
  `ANALYZE`, one after another, each in a
  backend of its own under `statement_timeout` of five minutes and
  without parallel workers, its plan kept with the run; the backend's
  peak memory read from the operating system by its process, its
  lifetime peak of physical memory on macOS and its `VmHWM` on Linux.
  With `--file` and `--query` it observes a query over a file of
  ClickBench's table the same way: its sparse queries, Q21 to Q24, over
  its one file, for the case the change does not bound. A run is kept under
  `target/bench-runs/wide-<id>/`, and `cargo run --release -p
  tessera-wide -- report <dir>...` prints runs side by side, each with
  the revision it installed. The hypothesis written before: after the
  first pull request the peaks are those of today where today reads, and
  every file reads; after the second, a peak passes the file's largest
  page times four by at most twice the budget, the reads' and the values
  made, and for `ANALYZE` by the sample's tuples too, 256 MiB and one
  tuple.

## Decisions of the maintainer

- 2026-12-19: the idea reviewed by Codex alone, Fable being out of its
  limit.
- 2026-12-20: of three ways, a strict bound for every file, no errors
  with a bound for files of like width, and no errors alone, the
  second.
- 2026-12-21: the wrap of the offsets of `DELTA_BYTE_ARRAY` values
  fixed apart first; the sample's count chosen once, without a second
  draw; after the third review, damaged files split off into the change
  `parquet-declared-sizes`, and the format's own limits of sizes kept,
  so that a file the format allows meets no new error.
- 2026-12-21: after the seventh review, no further review of the text.
  The second pull request is taken as a direction, whose widths its code
  settles, from property tests on (decision 7); Codex and Fable review
  the code.
- 2026-12-21: the crate's refusals to skip some pages of integers fixed
  apart, before this change; a chunk that leaves its dictionary takes
  its width from its footer and its dictionary, not from a measurement,
  and the case that misses is named in "What we do not do".
- 2026-12-24: the proposal approved.
- 2027-01-01: the second pull request waits. After the first come the
  comparison of the reader with Apache's own and the decision whether
  other databases get the reader as a crate; the roadmap has both.

## Files

- `crates/tessera-parquet/src/group.rs`, `group/pass.rs`, `reader.rs`,
  `column.rs`, `pages.rs`: the reads, the widths, a dictionary's mean
  entry from its page's header, the batch's rows, when a reader is
  built anew, the bytes of a column for the sample.
- `crates/tessera-parquet/src/c/`, `parquet/tessera_parquet_reader.h`,
  `.github/entry-points.txt`: the batch's rows, the budget of a group's
  reading, the bytes in a column's information, the bound of a value's
  bytes in the text entries' comment.
- `parquet/node.c`, `parquet/scan.c`, `parquet/analyze.c`,
  `parquet/files.c`, `parquet/tessera_parquet.h`: the strings in
  pieces, a batch's rows at a time, the sample's count, the limits and
  their injection points.
- `crates/tessera-parquet-testing/`: the generator of wide files.
- `tools/tessera-wide/`, its README: the observation of memory.
- `test/tessera_parquet_test.c`, `test/Makefile`,
  `test/sql/parquet_wide.sql`, `test/expected/parquet_wide*.out`,
  `test/sql/parquet.sql`: the limits lowered, the scenarios.
- `docs/parquet.md`: the sample's count.
- `openspec/specs/string-bytes/design.md`: strings checked and made by
  reads and batches, not by windows of 1024 rows.

## Tests

- Rust, the property of decision 7 over random files, and what it
  finds, a test each.
- Rust, with the budget lowered by its argument and values scaled to it:
  reads of plain, dictionary, Snappy, fixed-length and
  `DELTA_BYTE_ARRAY` chunks of values wider than a share, narrower, and
  empty, each read's rows within the column's share; a dictionary's mean
  entry from its page's header, of strings and of none, and from one
  past a kilobyte; a chunk whose rows are all `NULL`, of strings and of
  a fixed length; a chunk that leaves its dictionary, by its footer and
  its dictionary; values together among `NULL` rows that no footer
  counts; a chunk of 64-bit offsets read one row first, at the group's
  first row and at a later one, after a run of `NULL` values, and its
  reads built anew as its width grows; a dictionary chunk whose footer
  does not say its pages' encodings, from its mean entry, after it
  leaves a dictionary of narrow entries for plain pages that repeat a
  wide value, and after one of no entry; asks that span reads, in both
  forms, those of bytes without a copy and with the indexes of one
  dictionary alone, an ask that repeats the last and one within a read
  kept, allocating nothing under `--cfg count_allocations`, and asks of
  rows behind them, against a read row by row; the pass over runs of 1,
  3, 17, 63, 64, 65, 127 and 1024 rows at any start of a window; the
  batch's rows by value widths, whichever form asks, a one-row first
  batch where a chunk of unknown width is not yet read, none otherwise,
  and a scan of no column.
- Rust, in `crates/tessera-parquet/src/c/tests.rs`: the new entry, the
  bytes of a column for the sample, and runs cut by the bound of 7
  bytes against the sizes the text entries give.
- SQL: the spec's scenarios in `test/sql/parquet_wide.sql`, with Tessera
  off and on, in parallel with the lowered limits reaching the workers
  and their notices seen, through a cursor and a rescan; a grouping and
  a `LIKE` over a wide column, which ask for bytes; an `ANALYZE` whose
  strings are cut, seen by its notice; a sampled tuple that fills one
  allocation exactly and one that passes it by a byte; the scenario
  "Rows from the files" in `test/sql/parquet.sql` over narrow values.
- `tools/tessera-wide`: its files' specs, its arguments, and the
  readings of a process's peak from the operating system.
