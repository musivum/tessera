## ADDED Requirements

### Requirement: Every layout of the spill's header checked at load
Beyond the sizes and offsets that "The C API over the crate" names,
the kernels' module SHALL compare with the library, when it loads,
every constant of `tessera/spill.h` that mirrors one of `relspill`,
such as `TESS_SPILL_COLUMNS_PLACE_BITS` and
`TESS_SPILL_COLUMNS_MAX_WORDS`, the alignment of every type of it
that mirrors one of the crate, the opaque buffers of a machine's state
among them, and the offset of each field of `TessSpillEntry`. It
SHALL refuse a library that differs in any of them.

#### Scenario: A layout of the spill's header that differs
- **WHEN** the library gives, for one of these constants or types,
  another value or alignment than the header, or another size or
  offset of a field of `TessSpillEntry`
- **THEN** the kernels' module refuses to load
- **Verified by:**
  `test/sql/kernels.sql::tessera_test_kernels_layout_refuses`

## MODIFIED Requirements

### Requirement: A reference to a by-reference value
A word of a record or of a row that refers to a by-reference value SHALL
be the reference of "A reference to a value" of the spec of `relspill`:
`tess_spill_value_byte` SHALL give the byte it names, and
`tess_spill_value_in` the value it names in the one chunk of values of
a chunk of columns, or none when it is no reference into them. A reader
of a chunk of columns from a file MUST refuse, as damaged data, a word
of a by-reference column that is no reference into its chunk of values.
A reader of any value through a reference from a file MUST refuse, as
damaged data, a chunk it did not read and a value that does not end
inside its chunk. The bytes a reference names SHALL be the value's own,
as `datumCopy` copies them: an expanded object, which is a pointer into
its owner's memory, SHALL be flattened, and
`tess_spill_columns_append`, which copies a batch's values by their
bytes, SHALL refuse one.

#### Scenario: What is a reference into a chunk of values
- **WHEN** a word names the first or the last byte of a chunk of
  columns' one chunk of values; and a word is 0, a bare offset, names
  another chunk, or names the byte past the chunk
- **THEN** the first two give the value's place and the others are no
  reference; the report of such a word in a row read back is damaged
  data, SQLSTATE `XX001`
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_value`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(28)`

#### Scenario: A value read back whole
- **WHEN** a reference read back names a chunk past those read, one not
  read, one other than the chunk read with it, or the byte past its
  chunk; or a varlena longer than the bytes left, one whose header of 4
  bytes the chunk cuts, a compressed one whose header of 8 bytes the
  chunk cuts, a TOAST pointer into a process's memory, a C string
  without its end, a value of a fixed length past the chunk; and when
  values of each kind end at the chunk's last byte
- **THEN** the first are damaged data, SQLSTATE `XX001`, and the last
  are read
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_sqlstate(33)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(34)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(41)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(35)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(36)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(37)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(42)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(38)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(39)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(40)`;
  `test/sql/spill.sql::tessera_test_spill_value`

#### Scenario: An expanded value copied flat
- **WHEN** an expanded array is copied, kept as a row's value, spilled
  in the rows of a grouping, or sent by a parallel worker, and its
  object is then freed
- **THEN** each copy reads back as the array's flat bytes, and both
  queries give the results they give without Tessera
- **Verified by:** `test/sql/rows.sql::tessera_test_rows_value`;
  `test/sql/agg.sql::An expanded array as a generic aggregate's argument`;
  `test/sql/parallel.sql::An expanded array computed in the workers`

#### Scenario: An expanded value refused by the append of columns
- **WHEN** `tess_spill_columns_append` is given an expanded value,
  read-only or read-write, after a plain one in the same row
- **THEN** it refuses the call with the host's own reason in its
  status, not the rule of the spill that met it, and copies nothing
- **Verified by:**
  `crates/tessera-capi/tests/spill.rs::rows_of_datums_append_to_a_chunk_of_columns`

### Requirement: The writer and the reader of chunks of columns
`TessColumnsWriter` SHALL append a batch's rows to its chunk of
columns, their by-reference values copied into the chunk's own values,
until the chunk is full of rows or of values. A row whose values pass
an empty chunk's values SHALL grow them, and the writer SHALL keep them
grown. `tess_columns_writer_write` SHALL write the chunk as its pair
and start it anew, as `tess_columns_writer_reset` does without a write.
`TessColumnsReader` SHALL load a pair into buffers of its own and check
it whole (`tess_columns_reader_load`), or show a chunk that a writer of
the query filled in memory, unchecked (`tess_columns_reader_show`). It
SHALL give the rows by windows of Datums and one Datum at a time, a
value by reference as a pointer into the values, valid until the next
load or show.

#### Scenario: Rows through the writer and back through the reader
- **WHEN** rows of a column by value and of a varlena, with NULLs and
  one value larger than a chunk's values, are appended, written as
  pairs, loaded and read by windows
- **THEN** every row reads back as written, the large value first in a
  chunk of its own, and the values grown for it stay for the chunks
  after it
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_columns`

#### Scenario: A chunk with no values
- **WHEN** a writer writes a chunk whose rows have no value by
  reference, and a reader loads it
- **THEN** the chunk is written as its rows alone, with no block of
  values, and loads as a pair does, every word and NULL the one written
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_columns`

#### Scenario: A chunk shown from memory, and buffers handed over
- **WHEN** a writer's chunk is shown through a reader and the next pair
  loaded after it; and a loaded pair's buffers are handed over before
  the next load
- **THEN** the window reads the shown chunk where it lies, and the load
  reads into the reader's own buffers; the buffers handed over keep
  their values after the next load, and a reader freed holds none
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_columns`

#### Scenario: A chunk the host cannot give
- **WHEN** a row that `tess_spill_columns_append_partitioned` appends
  asks for a chunk of columns by a number that fits in a reference,
  and the host cannot give that chunk: one that is gone, or one past
  the chunks it was given
- **THEN** it refuses the call with the host's own reason in its
  status, not the rule of the spill that met it
- **Verified by:**
  `crates/tessera-capi/tests/table.rs::rows_of_70_words_append_by_partition`

### Requirement: A shared set
In a shared set every participant SHALL write a file of its own in the
query's shared file set, named `<name>.<participant>`, which ends with
its lists and its trailer as every set's file does. Once a participant
has finished its set, any participant MUST be able to open that
participant's file and read a partition's blocks from it, each reader
at a position of its own. A file that the crate's reader refuses, as
"The file of a set" of the spec of `relspill` says, MUST be refused as
damaged data. `temp_file_limit` applies to a participant's
file as to a serial set's. A participant that wrote no block has no
file, and its partitions open as no reader. A participant's file is
deleted when the participant frees its set, and the files that are left
when the last participant detaches from the shared memory.

A file set that is used again, by a node that runs anew in the same
query, MUST be reset first: `tess_spill_shared_reset` SHALL delete every
participant's file, so that nothing of the earlier use is read.

A partition on disk that one participant takes alone SHALL be joined
by that participant alone, as the actions of the crate's machine say:
split, or read in pieces when it does not fit the participant's room,
no record read apart from the values it refers to.

The format has no mark of a finished file. The caller ensures that a
participant's file is opened only after that participant finished its
set, and that the opener finished its own.

A reader of another participant's file SHALL take the bounds the
participants agreed on. Each gives the bounds of its finished set,
`tess_spill_bounds`: the longest chunk its `TessSpillConfig` names, and
the longest chunk of values it wrote. The caller gives the largest of
all to every participant's set through `tess_spill_agree`, and a set
MUST refuse to open another participant's file before that call. Bounds
below those of the blocks a participant wrote, and an agreement of a
serial set, MUST be refused as a misuse.

#### Scenario: A participant reads another's file
- **WHEN** two participants write blocks to a shared set and a third
  writes none, they finish, and each of the two opens the other's
  partitions, two readers on one partition among them
- **THEN** every reader gets that participant's blocks in order, the
  readers do not disturb each other, a partition of the participant
  without blocks opens as no reader, a partition its writer dropped
  opens as no reader for the writer and is still read by the other, and
  a participant that releases its set leaves its file readable by the
  other
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_shared`

#### Scenario: Bounds agreed by the participants
- **WHEN** participants of a shared set agree on the bounds of their
  blocks, and one of them wrote a partition of more blocks than a
  reader's page of entries and a chunk of values longer than any chunk;
  or a join that spills keeps values longer than any of its chunks
- **THEN** every participant reads the others' blocks back; a chunk of
  values longer than the agreed bound is damaged data; a file opened
  before the agreement, an agreement below a participant's own blocks
  and an agreement of a serial set are internal errors, SQLSTATE
  `XX000`
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_shared`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(44)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(45)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(46)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(47)`;
  `test/sql/join.sql::spec: spill-format/Bounds agreed by the participants`

#### Scenario: A partition joined alone
- **WHEN** a shared join spills a partition whose values are larger
  than a participant's room, and one participant takes it alone
- **THEN** that participant alone joins it, split or in pieces, and the
  join gives the rows it gives without Tessera
- **Verified by:**
  `test/sql/join.sql::spec: spill-format/A partition joined alone`

#### Scenario: A file without its lists
- **WHEN** a participant's file ends without a trailer, the trailer's
  magic, counts or fingerprint do not match, a list counts more blocks
  than the lists hold, in the partition that is opened or in another, or
  a block's entry ends past the file's blocks, runs into the next block
  of its partition, is shorter than a header or is longer than the
  longest block the set takes; or the file is opened before its writer
  finished it
- **THEN** opening it fails as damaged data
- **Verified by:**
  `test/sql/spill.sql::tessera_test_spill_sqlstate(7)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(10)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(11)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(12)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(17)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(18)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(22)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(24)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(25)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(26)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(27)`

#### Scenario: A file set used again
- **WHEN** two participants write to a shared set and leave their files,
  the file set is reset, and in its second use one of them writes
  nothing
- **THEN** every partition of that participant opens as no reader, and
  the other's blocks of the second use read back
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_reset`

### Requirement: Reading a partition
`tess_spill_open` SHALL give a reader at a partition's first block with
a buffer as large as the partition's largest block, so that the memory
of a read is known before it starts. `tess_spill_read_header` SHALL read
the next block whole and check it as the crate's reader does, and also,
for a packed body, against the length that the body's own counts give;
it answers false at the partition's end. `tess_spill_read_body` SHALL
then give the body, unpacked when it was stored packed.
`tess_spill_seek` SHALL move a reader to a block by the position
`tess_spill_write` returned for it; any other position is a misuse of
the call. `tess_spill_drop` SHALL forget the caller's list of a
partition's blocks, which the caller then opens as no reader; the bytes
stay in the file until the set goes. A shared set SHALL refuse a drop
before it is finished, as its finish writes the lists the others read.
`tess_spill_stats` SHALL give the blocks and the bytes written, headers
included, and the partitions that have blocks. Freeing or releasing a
set closes its open readers, which the caller MUST NOT use afterwards.

#### Scenario: Read to the end, reopen, drop
- **WHEN** a partition is read to its end, opened again, and then dropped
- **THEN** the second reader starts at the first block, and after the
  drop the partition opens as no reader and is no longer counted among
  the partitions with blocks
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_serial`

#### Scenario: A reader goes to a block by its position
- **WHEN** a reader seeks to the position a write returned, in a serial
  set and in another participant's file of a shared set
- **THEN** the next header and body are that block's
- **Verified by:** `test/sql/spill.sql::tessera_test_spill_serial`;
  `test/sql/spill.sql::tessera_test_spill_shared`

#### Scenario: A block that is not where the list says
- **WHEN** a block's header names another partition or level than the
  reader's, its lengths do not match the bytes on disk, or its body
  length is not what its packed body unpacks into
- **THEN** the read fails as damaged data
- **Verified by:**
  `test/sql/spill.sql::tessera_test_spill_sqlstate(13)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(14)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(15)`;
  `test/sql/spill.sql::tessera_test_spill_sqlstate(19)`

#### Scenario: Values longer than a chunk read back
- **WHEN** a join that spills alone keeps values longer than any of its
  chunks
- **THEN** the values read back under the bounds their set gives, and
  the join gives the rows it gives without Tessera
- **Verified by:**
  `test/sql/join.sql::spec: spill-format/Values longer than a chunk read back`
