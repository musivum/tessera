## Why

The Parquet reader sizes its work in rows, not in bytes. A window is
1024 rows of each column read, a batch 64 rows, the sample of
`ANALYZE` up to 30 000 rows at the default target, and each holds its
values whole. On narrow data that is a few hundred kilobytes. On wide
values it fails or grows without a bound. Files of one group of rows,
written by the `parquet` crate's `ArrowWriter` without a dictionary or
compression, a `bigint` and a `bytea` column, read on PostgreSQL 19:

- 1100 rows of 1 MiB: the wrapper's rows (Tessera off) fail with
  `invalid memory alloc request size 1073745920`, the arena of a
  window's 1024 values; `ANALYZE` fails the same way. The source's
  batches (Tessera on) read the file, and the backend's resident
  memory, sampled every 50 ms, reaches 822 MiB.
- 1100 rows of 4 MiB: the rows fail at 4294971392; the batches read
  it, at 4.3 GiB resident.
- 70 rows of 17 MiB: both fail, the batches at 1140850944, the arena
  of a batch's 64 values. The file's pages hold up to 8 values, 136 MiB.

The first kind is an error a query cannot get past. The second is
worse. The reader's windows are memory of the Rust allocator, outside
PostgreSQL's accounting. When it runs out, Rust aborts the process or
the kernel kills it, and the postmaster ends every session of the
cluster.

A report on pg_duckdb, which ran out of memory sorting wide rows in
parts of a fixed count of rows, prompted the test. The change takes
up the roadmap's entry `parquet-wide-values`. The maintainer chose, of
three ways weighed, the one that removes every error of an
allocation's size and bounds memory by bytes for files whose values
in a column chunk are of like width, and names the cases it does not
bound. Damaged files, whose sizes and counts can ask for memory their
bytes never held, are the change `parquet-declared-sizes`.

## What Changes

Two pull requests.

The first removes the errors of an allocation's size:

- The node's batches, the wrapper's rows and `ANALYZE` make a column's
  strings in as many allocations as PostgreSQL's limit of one needs, a
  value never split, through one function of the C side and the
  reader's entries as they are.
- `ANALYZE` samples fewer rows where the footers show wide rows: as
  many as an estimate of 256 MiB holds, chosen before any row is drawn,
  so that each row stays as likely as another. A sampled row whose
  tuple would pass one allocation raises `54000`.

The second bounds memory by bytes:

- A column reader asks the `parquet` crate for as many rows a call as
  its share of a read budget of 128 MiB holds by the bytes a read takes
  for a row, one at least and 1024 at most. A batch, of the node, of
  the wrapper's rows or of `ANALYZE`, holds as many rows as the budget
  holds by the bytes of the rows' values, one at least and 64 at most,
  whether a consumer asks for values or for bytes.
- A width comes from the column's type, from the footer, or from the
  header of the chunk's dictionary page, read once a group: its mean
  entry. A chunk whose footer and header do not give it, such as one of
  `DELTA_BYTE_ARRAY`, one with a dictionary whose footer does not say
  how its pages are encoded, or one whose footer does not count its
  `NULL` values, is measured from what each call gave, from a first call
  of one row where nothing is known.
- This pull request is a direction: how a width is learned is settled in
  its code, which starts with a property test over random files. The
  design says what it may change and what it must ask.
- ClickBench's file keeps calls of 1024 rows and batches of 64; windows
  stay 1024 rows.

Not changed: the limit of one value, which PostgreSQL sets at 1 GB
(`54000` as now); the limit of a group's rows. Not bounded, and named
in the design: a chunk of unknown width first asked after its group's
first batch, up to 64 of its values at once; a sparse selection, whose
read may keep a page for each row it reads; pages, which the writer
sizes and the reader holds whole; a dictionary kept twice, by the
clauses and by a read; the lengths a delta encoding of strings decodes
for a page; values of unlike widths in a chunk, among them a dictionary
of narrow entries before wide plain values; one row past the budget;
memory that follows a group's rows; the budget, which each scan and each
parallel worker holds apart.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `parquet-fdw`: two requirements added, wide values read without an
  error of an allocation's size, and the sample of `ANALYZE`, its count
  chosen by an estimate of its bytes; the requirement "Estimates and
  ANALYZE" keeps its scenario of every group sampled for narrow values.

## Impact

- **Capability** `parquet-fdw`: its spec, its design (the reads, the
  node's batches, the wrapper's rows, `ANALYZE`, memory) and its
  contract, which gains the rule "Reads and batches follow the bytes of
  a row", checked by Rust tests.
- **Code:** the reader, `crates/tessera-parquet` (the reader of groups,
  the column reader, the pass over the clauses, the reading of a
  dictionary page's header); the module's C side,
  `parquet/node.c`, `parquet/scan.c`, `parquet/analyze.c`,
  `parquet/files.c`; the reader's C header
  `parquet/tessera_parquet_reader.h`, which gains an entry for a
  batch's rows, a budget for a group's reading and a column's bytes
  for the sample in its information, the entry listed in
  `.github/entry-points.txt`; `docs/parquet.md`; the design of
  `string-bytes`; a tool `tools/tessera-wide` that observes a
  backend's peak memory.
- **Tests:** a suite `test/sql/parquet_wide.sql`, with limits lowered
  through injection points; `test/sql/parquet.sql`;
  `test/tessera_parquet_test.c`, whose helpers expect full batches; a
  generator of wide files in `crates/tessera-parquet-testing`.
- **Settings and public headers:** none. The limits are constants.
- **Speed:** the making of strings, the reads and the batch's cutting
  are on the path of every Parquet scan: each commit that changes them
  shows its machine code and a count, and each pull request is counted
  and timed on ClickBench.
- **Depends on:** the change `parquet-reader-boundary` closed, since
  its stage 2 moves the pass over the clauses into the reader of
  groups, which this change alters; the fix of the offsets of
  `DELTA_BYTE_ARRAY` values merged; the fix of the skips the `parquet`
  crate refuses merged. The crate cannot skip values of a page of
  `DELTA_BINARY_PACKED`, a delta encoding of integers, whose miniblocks,
  the parts of a block, hold other than 32 or 64 values, nor of a 32-bit
  column over a part of a miniblock whose deltas are all one value,
  where that value times the count skipped passes 32 bits. A read of the
  same values works. A selective scan meets it today, as `XX001`; a
  sample of fewer rows would meet it on tables whose sample reads every
  row now.
