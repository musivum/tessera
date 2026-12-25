## 1. The proposal

- [x] 1.1 The proposal, the design, the specs and the tasks; the
      roadmap's entry `regexp-brackets-and-escapes` names the change.
      Check: `openspec validate regexp-brackets-and-escapes --strict`;
      `.github/scripts/check-specs.sh`
- [x] 1.2 The reviews of the plan by Codex and Fable, their findings
      checked and settled in it.
- [x] 1.3 The maintainer's approval of the plan, and their answer to the
      design's question. No code before it.

## 2. The forms

- [ ] 2.1 `bench/pg/regexp.sql` gains the three cases and the three
      twins of the measurement plan, and `bench/pg/README.md` describes
      them. No code changes: this commit is the base of the count.
      Check: on a local cluster each new case run once with `EXPLAIN
      (VERBOSE)`, its plan a batch node's; the results of each case and
      its twin equal; no count
- [ ] 2.2 The crate takes the forms. From this commit the step computes
      their rows with regard to case, so it brings their checks in SQL
      too. Without regard to case a range beyond ASCII still lacks its
      rows there, and the core answers.
      - The crate: in `crates/pg-regex/src/parse.rs` the escapes of
        decision 1 and the members of decision 2; the cases of a range
        by one walk of its rows, as decision 3 says, and no walk with
        regard to case. The documentation of `Regex::new`,
        `Regex::with_options`, `Options::case_insensitive` and `Cases`
        lists the forms, the greedy `\x`, the backspace `\b`, and the
        rows a range needs, with an example of `[^\x00-\x7F]`.
      - The tests of the crate: each escape, the digits read greedily
        and their limits, the refusals with their places; each twin of
        the measurement plan making one parsed pattern with its case,
        and `[^\x00-\x7F]` apart from `[^[:ascii:]]` by a table that
        gives `i` the upper case `İ`; the patterns of decision 4 in the
        gate with their pins; the test of allocations.
      - The rows that the property tests and the fuzz target build: a
        row for U+0000 and for each character of a range that fits the
        step's bound. Where a row is lacking, a refusal for it is no
        difference of the two readings.
      - The tool: the recognizer first; then the world of brackets,
        `brackets.txt`, and its test `the_world_of_brackets`; the new
        atoms and letters of the worlds of case; the tables of cases
        with the characters of ranges, their cases as candidates and
        U+0000, in `corpus.rs` and in `cases.rs`, whose table
        `count --cases` reads; the list written by hand; the counts the
        tests pin; the corpus made again.
      - In SQL: the marks of the scenarios "Filters, matches and
        replacements with ranges and codes" and "The core's errors of a
        range and a code" in `test/sql/types.sql` and
        `test/sql/source_scan.sql`, and the queries of decision 5 in
        `test/greengage/sql/regexp.sql`, each expected file's diff read
        before it is copied; `docs/limitations.md` and
        `docs/kernels.md`.
      Check: `cargo pg-regex-check corpus --out` a folder of its own on
      PostgreSQL master, 19 and 18, each compared by `diff -ru` with
      `crates/pg-regex/tests/corpus`, the change of each file read
      first; `cargo pg-regex-check compare` on master; `make
      rust-check`; `RUSTFLAGS="--cfg count_allocations"
      CARGO_TARGET_DIR=target/count-allocations cargo test --locked -p
      pg-regex --test alloc`; `cargo public-api -p pg-regex -sss`
      unchanged; the fuzz target run for a minute on the pinned nightly;
      `make && make install`; `make installcheck
      EXTRA_REGRESS_OPTS="--temp-instance=$PWD/test/tmp_check"` on
      master with assertions and injection points, 19 and 18; the suite
      `regexp` of Greengage, as `docs/greengage.md` runs it;
      `.github/scripts/check-specs.sh`; the mutants of the diff by
      `.github/scripts/mutants.sh`, as `docs/measuring.md` runs it;
      then, on a quiet machine after the maintainer's word, the gate
      timed as `the_classes_of_unicode` documents: a compiling or a
      refusal past 90 ms that decision 4 does not name is a stop for
      them
- [ ] 2.3 The step gives the cases of a range. In `kernels/regexp.c`
      `regex_cases` notes the ranges beyond ASCII, joins them with ASCII
      and the pattern's own characters, and gives each character a row
      where all of them fit `TESS_REGEX_CASES_MAX`, and today's rows
      where they do not; surrogates get none. The room of the table is
      taken by the count, before a row is written. The comment of the
      constant in `include/tessera/text.h` says so. The test module and
      `test/sql/kernels_module.sql` gain the scenario "The rows the
      crate computes with ranges and codes"; the two SQL suites gain
      "Ranges and codes without regard to case", and Greengage's
      `~* '[а-я]+'`; `docs/kernels.md` and `docs/limitations.md` name
      the bound and the codes. Check: `make && make install`; `make
      installcheck
      EXTRA_REGRESS_OPTS="--temp-instance=$PWD/test/tmp_check"` on
      master, 19 and 18; the suite `regexp` of Greengage;
      `.github/scripts/check-specs.sh`
- [ ] 2.4 The comparisons past the corpus: the live comparison of
      `pg-regex-check` draws ranges beyond ASCII and escapes, with the
      cases of every character of a drawn range; `tessera-crosscheck`
      gains `[^\x00-\x7F]`, `[а-яё]+`, `[À-ÿ]+`, `[\[\]%]` and
      `\u00e9`. Check: `cargo pg-regex-check compare` on master, 19 and
      18 under `C`, and on master under ICU and libc as `nightly.yml`
      runs it; `make crosscheck`; `cargo test --locked -p pg-regex-check
      -p tessera-crosscheck`

## 3. The count

- [ ] 3.1 The measurement plan, on an idle machine after the
      maintainer's word: the machine code of the loops first, then the
      count of 2.1 against 2.4. A threshold passed is a stop for
      them. The record goes to `docs/benchmarks/`. Check: the ids of the
      runs in the pull request's Performance

## 4. The close

- [ ] 4.1 The outcome, the description of the pull request, approved by
      the maintainer first; then `openspec archive`, its folder deleted;
      the designs of both capabilities updated; `the_world_of_brackets`
      among the checks of the contract's rule "PostgreSQL's answer or a
      refusal"; the forecast of `regexp-functions` corrected as the
      design's decision 7 says; the slow compiling of decision 4 in the
      roadmap's "Not placed"; the roadmap's entry removed. Check:
      `.github/scripts/check-specs.sh`
