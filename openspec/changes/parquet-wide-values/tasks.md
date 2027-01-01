Each task is one commit that builds and passes its checks alone. The
change `parquet-reader-boundary` is closed, and the fixes of the offsets
of `DELTA_BYTE_ARRAY` values and of the skips the crate refuses are
merged. The second pull request starts from `main` after the roadmap's
comparison with Apache's reader and the decision on a crate. Commands:

- "Suites": `make install`, then `make installcheck
  EXTRA_REGRESS_OPTS="--temp-instance=$PWD/test/tmp_check"`, on a
  PostgreSQL built with assertions and injection points.
- "Entries": `make rust-release` then
  `.github/scripts/check-entry-points.sh`.
- "Disasm": `cargo run --release -p tessera-bench -- --disasm --module
  parquet --base HEAD^ --candidate HEAD`, its difference read and
  explained in the commit's message.
- "Counted": `RUSTFLAGS="--cfg count_allocations"
  CARGO_TARGET_DIR=target/count-allocations cargo test --locked
  --release -p tessera-parquet --lib group::tests`, as CI runs it.
- "Round": on a machine idle as `docs/measuring.md` asks, with release
  builds installed, after `cargo clickbench check` of the same file, one
  round of `cargo clickbench run --mode on --counters --tries 5
  --workers 0 --work-mem 2GB --deadline 300 --files
  target/clickbench-one/hits.parquet` and the same with `--mode off`,
  over every query, in parts that each end within five minutes, of the
  commit and of its parent; the readings in the commit's message.
- "Memory": on an idle machine, with `PG_CONFIG` a release build, `cargo
  run --release -p tessera-wide -- run --deadline 300`, then the same with
  `--file target/clickbench-one/hits.parquet` and `--query` for each of
  ClickBench's Q21 to Q24; both again with `--source` and a worktree of
  the pull request's base; the runs compared by `cargo run --release -p
  tessera-wide -- report <dir>...` and copied under `docs/benchmarks/`.
- "Records": `cargo clickbench report <dir>...` over the runs kept, and
  the same report of `tessera-wide` over the runs of memory, their
  output in the record.
- "Specs": `.github/scripts/check-specs.sh`, judged by its exit code.

Before each pull request is pushed: `make rust-check`; the suites on
PostgreSQL 19 and 18 as well, since the change reads the core's sizes
of a tuple and its injection points; the mutants of its whole diff, as
`.github/workflows/mutants.yml` runs them; reviews by Codex and Fable,
their findings checked and answered.

## 1. The proposal

- [x] 1.1 The proposal, the spec's changes, the design and the tasks,
      reviewed by Codex and Fable and approved by the maintainer, the
      second pull request as a direction (decision 7 of the design); the
      documents follow the decisions. Check: `openspec validate
      parquet-wide-values --strict`; "Specs"

## 2. The first pull request: no error of an allocation's size

- [x] 2.1 The limits of the C side in one structure, the size of one
      allocation for strings and for a tuple and the bytes of a
      sample, passed to the injection point `tessera-parquet-limits` by
      a scan's every participant and by `ANALYZE`; the test module's
      callback that lowers each field apart; the suite
      `test/sql/parquet_wide.sql`, listed in `test/Makefile`, which
      stops at its start without injection points, with its expected
      file for each build. No limit used yet. Tests: a parallel scan
      whose workers reach the callback, seen by a notice. Check:
      `make rust-check`; "Suites"
- [x] 2.2 The strings in pieces: one function of the C side that makes a
      column's strings of the rows asked, cutting runs by the bytes form
      where the whole ask passes one allocation, and passes the
      injection point `tessera-parquet-strings-cut`; used by the node's
      batches, the wrapper's rows and `ANALYZE`; the text entries'
      comment gains the bound of 7 bytes. Tests: in
      `crates/tessera-parquet/src/c/tests.rs`, each row's bytes and 7
      bound the size the text entries give a run of any rows asked,
      values of 126 and 127 bytes and `NULL` values among them; the
      spec's scenario "Values that pass one allocation together" in
      `test/sql/parquet_wide.sql` under a lowered size of arenas, the
      cuts of each path, `ANALYZE` too, seen by their notices, Datums of
      earlier asks read after later ones. Check: `make rust-check`;
      "Suites"; "Disasm"; "Round"
- [x] 2.3 The sample's count chosen before the draw: each column's bytes
      for the sample, each chunk the larger of its decompressed bytes
      and its bytes before encoding, in the column's information beside
      the compressed bytes of the costs; the count used wherever the
      target was; a sampled row's tuple sized as `heap_form_tuple`
      sizes it and refused past one allocation; `docs/parquet.md`.
      Tests: the column's information in
      `crates/tessera-parquet/src/c/tests.rs`, chunks with and without
      the bytes before encoding mixed; tables of no rows and of no
      column read in `test/sql/parquet.sql`; the scenarios of the
      requirement "The sample of ANALYZE" in
      `test/sql/parquet_wide.sql`, under a lowered size of a sample and
      of a tuple, the rows sampled read from `ANALYZE VERBOSE`, and a
      tuple that fills the lowered size exactly; "Rows from the files"
      over narrow values, as the requirement "Estimates and ANALYZE"
      now says. Check: `make rust-check`; "Suites"; "Disasm"; "Round"
- [x] 2.4 The generator of `crates/tessera-parquet-testing` learns
      files of one group of wide values, plain, through a dictionary of
      a count of distinct values and a page limit given, or in
      `DELTA_BYTE_ARRAY`, with a write batch given. Tests: in Rust,
      files written and read back, their pages' encodings and counts
      checked. Check: `make rust-check`
- [x] 2.5 The tool `tools/tessera-wide`: `run`, which installs the
      release build of its worktree or of the one `--source` names
      through `tessera-pgtool`, starts its cluster, writes the design's
      files, and runs its queries, or `--file` and `--query`, each in a
      backend of its own under a timeout, reading the backend's peak
      from the operating system, its run kept with its plans and the
      revision installed under `target/bench-runs/`; `report`, which
      prints runs side by side; its README, and a line of
      `docs/measuring.md`. Tests: its files' specs, its arguments, the
      readings of a process's peak on macOS and Linux. Check: `make
      rust-check`
- [ ] 2.6 The part's design for the strings in pieces and the sample;
      the forecast compared and updated under "Architecture", the
      roadmap's entry for simplifying the part opened. Check: "Specs"
- [ ] 2.7 The counts and times of the measurement plan, `--mode on` and
      `--mode off`, on an idle machine, their record under
      `docs/benchmarks/`; "Memory". Check: "Records"; "Specs"

## 3. The second pull request: reads and batches by bytes

This pull request is approved as a direction: the property of 3.1 comes
before the code, and what it finds is an edit of the design in the
commit that settles it, its file kept as a test. The tasks after 3.1
follow the design as it is now, and change with it.

- [ ] 3.1 The property test of decision 7 of the design: the generator
      of random files in `crates/tessera-parquet-testing`, and
      `crates/tessera-parquet/src/reader/tests.rs`'s property over
      random selections and asks, that every row equals the one a read
      row by row gives. The part that bounds the bytes of each read and
      batch fails on today's reader: it is run once, what it finds is
      listed in the commit's message, and each commit below turns it on
      for the chunks it bounds. Check: `make rust-check`
- [ ] 3.2 Widths and batches by bytes: the read budget in the structure
      of limits, given to a group's reading; each column's read and
      value widths from its type, its footer and its dictionary page's
      header, read once a group, a chunk to be measured by its footer
      still; the entry `tess_parquet_group_batch_rows`, of the class
      `constant A5` in `.github/entry-points.txt`; the node cuts its
      batches to it and passes the injection point
      `tessera-parquet-batch-cut` when it cuts one below its capacity; a
      scan of no column keeps its capacity; the wrapper's rows and
      `ANALYZE` make a batch's rows at a time; the test module's helpers
      take batches of fewer rows. Reads stay of 1024 rows. Tests:
      `batches_follow_the_value_widths`, asked for values and for bytes;
      the mean entry from headers of each kind; the new entry in
      `crates/tessera-parquet/src/c/tests.rs`; the spec's scenario "Wide
      values on every path" in `test/sql/parquet_wide.sql` under lowered
      limits, the cuts of batches seen by their notices in the workers,
      the workers' launch and the plans checked. Check: `make
      rust-check`; "Counted"; "Entries"; "Suites"; "Disasm"; "Round"
- [ ] 3.3 Reads by bytes: a column reader's batch of the crate, the rows
      its share holds by its read width; an ask of values that spans
      reads joined into one array, at most a batch's rows, and one of
      bytes given from the reads in place, its hold keeping each; the
      reads of the last ask and its joined array kept until other rows
      are asked; the pass over the clauses in runs of at most a column's
      batch within its windows. Tests:
      `reads_follow_the_bytes_of_a_row`, asks that span reads, an ask
      that repeats the last and one within a read kept, allocating
      nothing, the pass over runs at any start, against a read row by
      row; the suites as they are, `parquet_cancel` with its counts of
      readers. Check: `make rust-check`; "Counted"; "Suites"; "Disasm";
      "Round"
- [ ] 3.4 Measured chunks: chunks of 64-bit offsets, read a row a call
      first and through `NULL` values; dictionary chunks whose footer
      does not say their pages' encodings, from their mean entry; chunks
      of views whose footer does not count their `NULL` values; readers
      built anew as the width grows; the batches of unknown widths.
      Tests: the measured reads and batches of the design's tests, their
      rebuilds counted. Check: `make rust-check`; "Counted"; "Suites";
      "Disasm"; "Round"
- [ ] 3.5 The contract's rule "Reads and batches follow the bytes of a
      row". Check: "Specs"
- [ ] 3.6 The part's design for reads and batches by bytes, and the
      design of `string-bytes`, whose strings are checked and made by
      reads and batches; the forecast compared and updated under
      "Architecture", the deviations entered in the roadmap's entry
      for simplifying the part, a second one over one boundary named
      there for the diagnosis of the next pull request on the part.
      Check: "Specs"
- [ ] 3.7 The counts and times of the measurement plan, and "Memory",
      on an idle machine, their record under `docs/benchmarks/`. Check:
      "Records"; "Specs"

## 4. The close

- [ ] 4.1 The maintainer approves the outcome. Then the spec's
      scenarios verified, the change archived into the spec and the
      folders `openspec archive` writes deleted, the roadmap's entry
      `parquet-wide-values` removed and what is left entered, the
      findings not decided put under "Not placed". Check: "Specs"
