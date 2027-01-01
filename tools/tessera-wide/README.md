# tessera-wide

A tool that answers one question: how much memory does a backend take to
read a Parquet file of wide values? A backend is the process of
PostgreSQL that serves one connection. A wide value is a string of a
megabyte and more: a thousand of them make a gigabyte, more than
PostgreSQL gives in one allocation.

The tool observes, it does not judge: no threshold, no exit code for a
peak that grew. That every such file reads at all is the promise of a
suite, `test/sql/parquet_wide.sql`, which lowers the limits of the
reader instead of writing gigabytes.

## Running it

`PG_CONFIG` names a release build of PostgreSQL; one with assertions is
refused, since their checks take memory of their own. The tool installs
Tessera there, so that build must not serve anyone else meanwhile.

```sh
# this worktree, every file
PG_CONFIG=... cargo run --release -p tessera-wide -- run
# another worktree, such as the base of a change, by the same tool
PG_CONFIG=... cargo run --release -p tessera-wide -- run --source ../base
# a few of the files
PG_CONFIG=... cargo run --release -p tessera-wide -- run --only plain-1MiB
# queries over a file of ClickBench's table hits
PG_CONFIG=... cargo run --release -p tessera-wide -- run \
    --file hits.parquet --query "SELECT ..." --query "SELECT ..."
# runs side by side
cargo run --release -p tessera-wide -- report target/bench-runs/wide-<id>...
```

A run stops `--deadline` seconds after its start, 300 unless given: the
build and a statement are stopped then, and a file being written is
finished. The run says how many of its statements ran, the one stopped
not among them. It keeps the readings it has where an error ends it. A
worktree built before for another version of PostgreSQL needs
`make clean` first.

## The files

They are written once, some 12 GB, into `target/wide-files`; remove that
directory after a change of the generator. Each holds one group of rows
and one column of strings.

- `plain-<width>`, `delta-<width>`, `dictionary-<width>`: 1100 values of
  1 MiB, 1100 of 4 MiB, 70 of 17 MiB. They are stored whole, in the
  encoding `DELTA_BYTE_ARRAY`, or through a dictionary of 50 distinct
  values. A page of data holds 8 values.
- `one-page-1MiB`: 1100 values of 1 MiB in one page of a gigabyte.

## The statements

Over each file, one after another:

- `SELECT sum(length(b))` with Tessera off, which takes the strings a
  row at a time, and on, which takes their bytes in place;
- `SELECT sum(ascii(b))` with Tessera on: `ascii` has no form for
  batches, so a batch makes PostgreSQL's values of its strings;
- `SELECT count(*) FROM (SELECT b FROM t GROUP BY b)` with Tessera on and
  `enable_sort` off, so that batches are grouped, by the strings' bytes;
- `ANALYZE`.

Each runs in a backend of its own, without parallel workers, under a
`statement_timeout` of five minutes. Its plan is taken in another
backend and kept with the run.

## The reading

After the statement, while the backend still lives, the tool asks the
operating system for the greatest memory the process ever had: on macOS
`phys_footprint_peak` of the command `footprint`, on Linux `VmHWM` of
`/proc/<pid>/status`. The two count different pages, so compare runs of
one system.

A cell of the report is the peak in MiB. A statement that failed has its
SQLSTATE before the peak; `died` stands for a backend that the system
killed, after which the run goes on once the server has recovered.
`run.json` in the run's directory holds the whole of it: the revision
installed, each statement's text, plan, time and error.
