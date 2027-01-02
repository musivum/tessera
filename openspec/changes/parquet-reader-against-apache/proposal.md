## Why

Tessera reads Parquet files through a reader of its own, the crate
`tessera-parquet`. It decodes pages by Apache's crate `parquet` and adds
four things: the order in which columns are read, the clauses of a
`WHERE` checked on the values as the file stores them, groups of rows
skipped by the footer and by dictionaries, and a decoder of Snappy.
Apache's crate has a filter of its own, which also checks clauses before
it reads the other columns.

The records compare Tessera's reader with its earlier versions and with
pg_duckdb, never with Apache's reader. So nobody knows what it gains
over a crate that anybody can take. The maintainer needs that answer to
decide whether the reader becomes a crate for other databases, the
roadmap's entry `parquet-reader-crate`. This change takes up the entry
`parquet-reader-against-apache`.

Tessera takes version 58.4 of `parquet`, and the newest is 60.3. Between
them the crate began to keep a list of rows as a mask of bits and made
it faster: the very part compared. A count against 58.4 would compare
Tessera's reader with one that nobody would choose today.

## What Changes

Two pull requests.

The first moves Tessera to `parquet` 60.3 and the crates of Arrow beside
it. Three things come with the new version:

- A file that Tessera writes marks its columns of floats with the
  format's new order of them, the total order of IEEE 754. A chunk that
  holds only `NaN` gets `NaN` as its least and greatest value, where it
  had none. By the format's rules, a reader that does not know the order
  leaves the least and greatest values of such a column unused.
- The crate no longer refuses a file's group of rows past the 32,768th.
  Tessera's writer refuses it itself, with the same error.
- Five crates leave the build, `thrift` and `uuid` among them, and three
  small ones of Arrow's own needs come.

The second adds the command `cargo clickbench readers`, which runs both
readers over ClickBench's file without PostgreSQL, and a way for our
reader to decompress by the crate `snap`, as Apache's does. It keeps the
record of the count, and closes the change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `parquet-copy`: the least and greatest value of a chunk of only `NaN`.

## Impact

- Capabilities: `parquet-copy`. Reading files promises nothing new.
- No public header, setting or SQL suite changes.
- Files written by `COPY TO` with `FORMAT parquet`: the order of floats
  and the count of `NaN` in the footer, and where pages end, since the
  crate now cuts a dictionary at its limit exactly and a data page by
  its bytes too.
- `tools/tessera-clickbench`: a new command.
- `docs/benchmarks/`: the record of the count.
