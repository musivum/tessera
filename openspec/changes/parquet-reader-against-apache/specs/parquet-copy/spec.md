## MODIFIED Requirements

### Requirement: Statistics, codecs and dictionaries
Every column chunk SHALL be compressed by the codec of the option
`COMPRESSION`, and its footer SHALL give the chunk's count of `NULL`
values and, where the chunk holds values that order, its least and
greatest, `NaN` left out unless the chunk holds nothing else. The footer
SHALL name the order of a column of floats as the total order of IEEE
754, and give the count of `NaN` in each of its chunks that holds a
value. A column of a type of fixed width SHALL also have a least and a
greatest value for each of its pages, in the column index of the format;
a column of strings or of `bytea` SHALL have them for its chunks only.
The bounds of a string or a `bytea` may be cut to their first 64 bytes,
as bounds that still hold, but a greatest value whose first 64 bytes
cannot be raised to a greater bound of that length, such as bytes that
are all `0xFF`, is kept whole. A column SHALL be encoded through a
dictionary, while the dictionary stays small, and plainly after, unless
its values in the first rows that the process writing the group takes,
at most 8,192 rows and fewer where they pass 16 MiB together, are more
than seven eighths distinct, `NULL`s left out: such a column, and a
column of `boolean`, SHALL be encoded plainly in every group that
process writes. The footer SHALL keep the schema of Apache Arrow that
the columns were written from, which other readers use.

#### Scenario: Groups skipped by their statistics
- **WHEN** a query of 2,100,000 rows ordered by a key is copied, and a
  query over the wrapper's table asks a range of the key inside the
  last group
- **THEN** its `EXPLAIN (ANALYZE)` shows two groups of rows skipped
- **Verified by:**
  `test/sql/parquet_copy.sql::-- spec: parquet-copy/Groups skipped by
  their statistics`

#### Scenario: Codecs and statistics
- **WHEN** the writer writes a chunk with `COMPRESSION snappy` and with
  `COMPRESSION uncompressed`, a chunk of only `NULL` values, of only
  `NaN`, of numbers and a `NaN`, of booleans, of a `bytea` of 100 bytes
  all `0xFF`, of `text` of 100 bytes, and a column of integers beside a
  column of `text`
- **THEN** the footer gives each chunk its codec, the chunk of `NULL`s
  no least or greatest value, the chunk of `NaN` the value `NaN` as both
  and the count of them, the chunk of numbers and a `NaN` the bounds of
  its numbers, the order of both columns that of IEEE 754, the chunk of
  booleans no dictionary, the chunk of `bytea` its greatest value whole,
  the long `text` its bounds cut to 64 bytes, the greatest one raised,
  the integers a column index and the `text` none
- **Verified by:**
  `crates/tessera-parquet/src/write/tests.rs::codecs_statistics_and_dictionaries`

#### Scenario: A dictionary where the first rows repeat
- **WHEN** the writer writes columns whose first rows hold 8 values of
  which 7 are distinct, 8 distinct values, only `NULL`s, and values
  all distinct over the first rows that repeat after them
- **THEN** the footer gives the first column and the column of `NULL`s
  a dictionary, and the column of distinct values and the column whose
  values repeat only after its first rows none
- **Verified by:**
  `crates/tessera-parquet/src/write/tests.rs::a_dictionary_where_the_first_rows_repeat`

#### Scenario: One choice of dictionaries for a process's groups
- **WHEN** a writer of single groups is given first rows that repeat
  and, after them, rows all distinct over three groups
- **THEN** each group it writes encodes the column through a
  dictionary, chosen from the first rows only
- **Verified by:**
  `crates/tessera-parquet/src/write/tests.rs::one_choice_of_dictionaries_for_a_writers_groups`
