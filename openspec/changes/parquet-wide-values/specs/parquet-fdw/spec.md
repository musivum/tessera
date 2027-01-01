## ADDED Requirements

### Requirement: Wide values
The wrapper's rows, the source's batches and a parallel scan of either
SHALL make the values of a table whose values each lie within
PostgreSQL's limit of one value without an error of an allocation's
size, the error PostgreSQL raises for one allocation past 1 GB, however
many such values they make at once, and `ANALYZE` SHALL sample such a
table without it. The existing limit of a group's rows keeps its
error. What a query does with the rows after the scan, such as a sort
or a tuple a parallel worker sends, keeps PostgreSQL's own limits.

#### Scenario: Wide values on every path
- **WHEN**, with the limits lowered, a table of wide `bytea` and
  `text` values, some kept through a dictionary, some plain and some in
  `DELTA_BYTE_ARRAY`, beside a narrow column, is read: in full, by
  clauses, under a sort and a grouping, through a cursor, as the inner
  side of a nested loop, and in a parallel plan, each with Tessera off
  and on; and is analyzed
- **THEN** each result equals the result over a heap table of the same
  rows, and `ANALYZE` ends without an error
- **Verified by:** pending

#### Scenario: Values that pass one allocation together
- **WHEN**, with the size of one allocation for strings lowered, the
  strings of a column that a batch of the source, the wrapper's rows and
  `ANALYZE` make at once pass it, among them `NULL` values, values of
  126 and 127 bytes, a run of values that fills one allocation exactly
  and one that passes it by a byte, and a value alone that fills one
  allocation with its header
- **THEN** the rows of each path equal those of a heap table of the
  same rows, and `ANALYZE` ends without an error
- **Verified by:**
  `test/sql/parquet_wide.sql::-- spec: parquet-fdw/Values that pass one
  allocation together`

### Requirement: The sample of ANALYZE
The sample of `ANALYZE` SHALL hold whole rows, each as likely as another
within one sampling of a table's files. It SHALL hold no row where the
files hold none or the table reads no column, and otherwise as many as
the least of the files' rows, the statistics target's rows, and the rows
that an estimate of 256 MiB holds, one at least. The estimate SHALL be
made from the bytes the footers give each column the table reads, before
any row is drawn. A sample MAY take more than 256 MiB where the rows'
widths differ from the footers' mean, as where a dictionary or the
encoding `DELTA_BYTE_ARRAY`, whose values share their starts, hide them,
and where it holds one row. A sample of fewer rows than the files'
groups holds no row of some groups. A sampled row whose tuple would pass
PostgreSQL's limit of one allocation SHALL raise `54000`. `ANALYZE
VERBOSE` SHALL report the rows sampled.

#### Scenario: A sample of wide rows
- **WHEN**, with the bytes of a sample lowered, a table of plain
  `bytea` values all of one length, wide enough that the estimate holds
  20 rows, fewer than the table and the statistics target, and an
  `integer` column of one value, is analyzed
- **THEN** `ANALYZE VERBOSE` reports 20 rows sampled, and `pg_stats`
  gives the wide column the average width PostgreSQL gives values of
  that length and the narrow column its one value as its common value
- **Verified by:**
  `test/sql/parquet_wide.sql::-- spec: parquet-fdw/A sample of wide rows`

#### Scenario: A sample of one row
- **WHEN**, with the bytes of a sample lowered, a table whose estimate
  holds less than one row is analyzed
- **THEN** `ANALYZE VERBOSE` reports one row sampled
- **Verified by:**
  `test/sql/parquet_wide.sql::-- spec: parquet-fdw/A sample of one row`

#### Scenario: A sampled row larger than one allocation
- **WHEN**, with the size of one allocation for a tuple lowered and
  that for strings not, `ANALYZE` samples a row whose tuple, its header
  with it, would pass the size of one allocation for a tuple, though
  each of its values fits
- **THEN** it raises `54000`
- **Verified by:**
  `test/sql/parquet_wide.sql::-- spec: parquet-fdw/A sampled row larger
  than one allocation`

## MODIFIED Requirements

### Requirement: Estimates and ANALYZE
The wrapper SHALL estimate a table's rows as the sum of its files'
rows, and the rows of a scan by PostgreSQL's selectivity of its
clauses. `ANALYZE` of a table SHALL sample its rows across its groups
of rows and store their statistics, as for a heap table. The wrapper's
and the source's paths SHALL cost the bytes of the column chunks they
read and the rows of the files they read, so that the source's path
over the columns a query reads costs less than the wrapper's rows over
the same columns.

#### Scenario: Rows from the files
- **WHEN** a table of three files of narrow values, each of four groups
  of 1000 rows that hold a value of a column no other group holds, is
  planned before and after `ANALYZE` at a statistics target of 20
- **THEN** the scan's rows equal the files' rows before, and after it
  `pg_stats` holds the table's columns, with values of every group
  among its common values or its histogram, and a clause's rows follow
  them
- **Verified by:**
  `test/sql/parquet.sql::-- spec: parquet-fdw/Rows from the files`

#### Scenario: The source chosen
- **WHEN** a query that the scan planner offers to sources reads a
  table with Tessera on, its clauses all checked by the source
- **THEN** the plan reads it through the source's node, not the
  wrapper's rows
- **Verified by:**
  `test/sql/parquet.sql::-- spec: parquet-fdw/The source chosen`
