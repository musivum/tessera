# Tasks

Each task of groups 1 and 2 is one commit that builds and passes its
checks alone. "The crate's checks" below are:

- `make rust-check`, and `cargo clippy --locked -p pg-regex --features
  model -- -D warnings`;
- `RUSTFLAGS="--cfg count_allocations" cargo test --locked -p pg-regex
  --test alloc`, and the same of `-p tessera-capi --test regexp_alloc`,
  in a target folder of their own;
- `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p pg-regex --no-deps`;
- the public API as CI lists it, against
  `openspec/specs/pg-regex/public-api.txt`, which the task updates;
- in `crates/pg-regex/fuzz`, `cargo fmt --check` and `cargo clippy
  --locked --all-targets -- -D warnings`;
- `.github/scripts/check-specs.sh`, the new files known to git.

A task that removes an item edits every link to it in the same commit,
those of the spec, of the designs and of the documentation. A task that
writes the test of a scenario marked `pending` names it there.

## 1. The plan

- [x] 1.1 The texts of the crate, of its tool, of its spec and its
      design name no host project. Check: the crate's checks; `git grep
      -i tessera` over the two folders gives the crate's address and the
      tool's use of `tessera-pgtool` alone
- [x] 1.2 The proposal, the design, the tasks and the delta of the spec,
      reviewed by Codex and Fable. Items that do not exist yet are named
      without a link. Check: `openspec validate pg-regex-api --strict`;
      `.github/scripts/check-specs.sh`

## 2. The API

- [x] 2.1 `RefusalKind::MissingCases` and `MissingClass`; `Class` gains
      `Hash`. The comparison tool (`compare.rs`, its acceptance of drawn
      patterns and its refusals of a bound), the fuzz target (its three
      checks by `Form`) and `tests/corpus.rs` ask for `Limit`, or name
      the kind they expect, where they asked for `Form`; no check reads
      the text of a missing fact. The errors of `Regex::new` and of
      `with_options` in the documentation. Check: the crate's checks; a
      new test of the scenario "A fact not given"; `cargo run --release
      --locked -p pg-regex-check -- compare`
- [x] 2.2 `Regex::new_without_groups` leaves, its documentation goes to
      `Options::without_groups`, and `Classes::with_alnum_over_ascii`
      takes the place of `with_ascii`; the model and the tests parse by
      options. In `tessera-capi`, `regex.rs` and `tests/text.rs`. Check:
      the crate's checks; `cargo test --locked -p tessera-capi`
- [x] 2.3 `Cases::c` and `Classes::c`. The tables against those the
      corpus keeps; under `C` the comparison tool and the corpus's list
      written by hand compile by them; the list gains ranges across the
      end of ASCII, and the corpus is made again into a folder apart,
      its difference read; the fuzz target gains a reading by them.
      Check: the crate's checks; `cargo run --release --locked -p
      pg-regex-check -- corpus --out target/pg-regex-corpus` and `diff
      -ru`; `compare`
- [x] 2.4 `find_batch` and `find_batch_from` return the slots answered.
      In `tessera-capi`, `regex.rs`. Check: the crate's checks, a test
      of the slice itself over reused slots more than the strings;
      `cargo test --locked -p tessera-capi`
- [x] 2.5 `Answer`; `Captures` is always a match; `find` gives an
      option; `Replacement::length` and `write` read answers; a slot not
      answered reads as given up. In `tessera-capi`, `regex.rs` and
      `tests/text.rs`; the tool, the fuzz target and the tests of
      allocations and of the stack. Check: the crate's checks; a new
      test of the scenario "An answer given up, or not given"; `cargo
      test --locked -p tessera-capi`; the machine code by the
      measurement plan's first step
- [x] 2.6 `Replacement::write` without a length. The two entry points of
      `tessera-capi` compare the buffer with the length C gives, after
      the check of the scratch area. The tests of a write its budget
      covers, and of one it does not, stay; `room_too_small` tries every
      shorter buffer, with guard bytes past it. Check: as 2.5
- [x] 2.7 The parameter `start` is named `start_chars`. Check: the
      crate's checks
- [x] 2.8 What a later version may change, said on the crate's page; the
      sentences on a budget, in three places, and on the groups of a
      match corrected; the README's first example by the facts of `C`,
      its example of a class not given kept. Check: the crate's checks

## 3. The outcome

- [ ] 3.1 The measurement plan carried out. Its report is kept as
      `docs/measuring.md` says if the family `regexp` was counted.
- [ ] 3.2 What CI runs for the changed parts, beside the crate's checks:
      `cargo publish --dry-run --locked -p pg-regex`, the tests of the
      packed crate and its dependencies by the commands of `ci.yml`;
      `make installcheck`; the corpus and `compare` on the last commit;
      the fuzz target for ten minutes; the mutants of the changed lines
- [ ] 3.3 Reviews by Codex and Fable over the whole branch, their
      findings fixed; the contract's procedure "A reference apart from
      the engine" followed and reported
- [ ] 3.4 Maintainer: the outcome approved.

## 4. The close

- [ ] 4.1 The change closed in one commit: the spec by `openspec
      archive`, the designs of `pg-regex` and `regexp-functions`, the
      contract's forecast, which did not name this change and says that
      an answer given up needs no new item, the names in the roadmap's
      entries, the folder deleted. Check: `.github/scripts/check-specs.sh`
- [ ] 4.2 Maintainer: the pull request opened and merged on the
      maintainer's word. Its "Architecture" says what the change touched
      against the forecast.

The plan of `pg-regex-repository`, on its own branch, is edited after
4.1: it starts from this API, its list of breaks follows "What a later
version may change", and the cleaning of the texts leaves its tasks.
