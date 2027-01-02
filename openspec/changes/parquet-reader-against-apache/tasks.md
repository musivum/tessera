Each task is one commit that builds and passes its checks alone, except
where it says that it is a run. Commands:

- "Suites": `make install`, then `make installcheck
  EXTRA_REGRESS_OPTS="--temp-instance=$PWD/test/tmp_check"`, on a
  PostgreSQL built with assertions and injection points.
- "Specs": `.github/scripts/check-specs.sh`, judged by its exit code.
- "Round": on a machine idle as `docs/measuring.md` asks, with release
  builds installed, `cargo clickbench run --mode on --counters --tries 5
  --workers 0 --work-mem 2GB --deadline 300 --files
  target/clickbench-one/hits.parquet`, over every query, in parts that
  each end within five minutes, of the commit and of its parent.

Before each pull request is pushed: `make rust-check`; the mutants of
its whole diff, as `.github/workflows/mutants.yml` runs them; reviews by
Codex and Fable, their findings checked and answered. Neither reads an
interface of PostgreSQL's core, so CI runs the suites on 19 and 18.

## 1. Tessera on `parquet` 60.3

- [x] 1.1 The five crates of Arrow at 60.3: the page indexes of a file
  written in parallel joined through the crate's builder, the bound on a
  file's groups kept by the writer, and the new order of floats in the
  spec. Checks: `make rust-check`, Suites, Specs.
- [x] 1.2 The layout of pages of integers kept for the one case that the
  crate still refuses to skip: it skips miniblocks of any size now.
  Checks: the tests of `delta` and `pages`, which see what the crate
  refuses; Specs.
- [x] 1.3 A run: Round of 1.2 and the base of the pull request, and the
  crate's memory over wide values, `cargo run --release -p tessera-wide
  -- run --deadline 300`. A query 2 per cent slower in cycles is counted
  again by servers, as the record of `parquet-wide-values` was, before
  it is believed.

## 2. The comparison

- [x] 2.1 In `tessera-parquet`, a way to read a file with every page and
  every dictionary page decompressed by the crate `snap`, off by
  default. Checks: a test that both ways give the same values, and that
  the switch reaches the dictionaries that groups are skipped by;
  `cargo run --release -p tessera-bench -- --disasm --module parquet`.
- [x] 2.2 `cargo clickbench readers --check`: our reader, the plain
  reference and their comparison over the seven queries.
- [x] 2.3 The ways of Apache's crate, the short recipe among them, each
  checked against the reference.
- [x] 2.4 The count: a process a query, the six orders of the sides, the
  ratio, its interval, and the verdict by the mark of the design. Tests
  of the verdict on made readings.
- [x] 2.5 A run: the pilot, the finalists over the whole file, the ways
  frozen in the record, and the gate. Past the gate nothing runs until
  the maintainer has decided.
- [x] 2.6 The recipe over the pages that Tessera's reader gives, as a
  side of its own and a step of the command. The full count, this task
  before, is not run: the pilot stopped it, and the maintainer decided.
  Checks: the tests of the command, which compare the side with the
  reference; a test that the entry reads what the crate's builder reads.
- [ ] 2.7 A run: that step over the whole file, and its record beside
  the pilot's.
- [ ] 2.8 The close: the spec's change into `parquet-copy`, the answer
  into the roadmap's entry `parquet-reader-crate`, this change's own
  entry out of the roadmap, the findings under "Not placed", this folder
  deleted.
