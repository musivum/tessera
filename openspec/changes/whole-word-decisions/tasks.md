## 0. How the work goes

The kernels are the crate `relkernels`, which lives in
`musivum/relblocks`, so the work is in two repositories, as the design's
"Steps" says. A task marked `relblocks` is a commit there; any other is
a commit here. Every task is one commit on the branch
`whole-word-decisions` of its repository, but the opening of a pull
request, which is a step of the work. Each commit passes the checks of
its repository: here `make rust-check` and
`.github/scripts/check-specs.sh`, run with the version of OpenSpec that
`ci.yml` names; the check named in a task comes on top. The work starts
after `bench-unlearned-inputs` is closed, and every base of a run is
after it.

The words used below:

- **"The sides"**: a run holds fixed the side a task does not change.
  A task of `relblocks` compares two checkouts of it, `--base-relblocks`
  and `--candidate-relblocks`, over one revision of Tessera, the last
  commit of 2.1 or later that the run names; a task here compares two
  revisions of Tessera, over the release both name or, before it, over
  one checkout given to both sides.
- **"The listings"**: `cargo run --release --locked -p tessera-bench
  -- --disasm` over the sides, over all programs, and the same with
  `--target aarch64-apple-darwin`.
- **"The counters"**: as root on the Intel Mac and on the M5 Pro,
  `tessera-bench` over the sides with `--bench <program>`, twice on each
  machine where the candidate's code changes, judged by the rule of the
  design's measurement plan, with the runs' directories in the commit
  and the pull request. The agent asks first; the maintainer runs and
  relays.
- **"The release"**: after the merge of a pull request of `relblocks`, a
  release of `relkernels` of the third number, and here `cargo update -p
  relkernels`, with `cargo metadata --locked` showing it from crates.io.

## 1. The proposal

- [x] 1.1 Write the proposal, the design and the tasks of this change,
      with `skip_specs: true`, and its entry in the roadmap, which
      takes `x86-row-paths` and the four findings. Check: `openspec
      validate whole-word-decisions --strict`;
      `.github/scripts/check-specs.sh`

## 2. The bounds

- [ ] 2.1 Cases of 8, 12, 16, 24 and 32 selected rows a word, at
      positions drawn anew in the form of `bench-unlearned-inputs`, in
      the reading fixtures of both widths, the matrices of the filters
      and of the comparisons, and `set_int32`. Check: `cargo test
      --locked -p tessera-capi --benches`; `tests/benchmark.rs` names
      the cases; `tessera-bench --base WORKTREE` over the programs that
      gained cases, as root and on the M5 Pro, for their noise
- [ ] 2.2 The rows build and the whole build of the design, on branches
      of `relblocks` never merged, measured against each other over the
      density cases and full words of every program, twice on each
      machine; the transitions of each family, storage and key count,
      with the ids of the runs and the instructions that show each
      path, in the design. Check: `.github/scripts/check-specs.sh`
- [ ] 2.3 `relblocks`: the bound of each family, a constant beside its
      driver, one for each architecture where the machines part. Check:
      the listings; the counters of each family's program at and around
      its bound
- [ ] 2.4 `relblocks`: the sets: the least rows from which a word pays
      whole, from a table of the measured key counts, in place of
      `WORD_KEYS`. Check: the listings; the counters of `set_int32`
- [ ] 2.5 `relblocks`: the sets count present rows, and skip a word
      without one. Check: `cargo test --locked -p relkernels`; the
      counters of `set_int32`, with `nulls-all`, `nulls-mixed` and
      `nulls-random`
- [ ] 2.6 `relblocks`: the families that decide on one word, on
      `nulls-all`: present rows where a whole word of NULL rows costs
      more than its rows. Check: the counters of each family changed
- [ ] 2.7 Open the pull request of 2.1 here before 2.2, so that every
      base is on `main`; then the pull request of 2.3 to 2.6 in
      `relblocks`; then the release, here. Check: every item of each
      description points to a test, a command or the id of a run

## 3. The place of the decision on x86-64

- [ ] 3.1 The control build of the design, on a branch of `relblocks`
      never merged, against the base, over the cases that go by rows:
      what the vector path costs them, with the ids of the runs, in the
      design. Check: `.github/scripts/check-specs.sh`
- [ ] 3.2 `relblocks`: the forms of the design for the drivers, each a
      hypothesis written down first, until the row cases are within the
      noise of the control or the search ends. Check: the listings; the
      counters of every program whose code changes, against the base and
      the control
- [ ] 3.3 `relblocks`: the loops of `count` and of the aggregates: each
      shape on the other machine. Check: the listings; the counters of
      `aggregate_int32` and `aggregate_int64`
- [ ] 3.4 `as_chunks` in `word_slots`. Check: the listings; the
      counters of every program whose code changes
- [ ] 3.5 Open the pull request of 3.2 and 3.3 in `relblocks`, then here
      the one of the release and 3.4. Check: as in 2.7

## 4. The fold of a full word, and the close

- [ ] 4.1 The forms of the design for `try_fold_words` on x86-64, each
      a hypothesis written down first. Check: the listings; the
      counters of `column_reader`, `aggregate_int32` and
      `aggregate_int64`
- [ ] 4.2 Write what this design decided, and why, into the
      documentation of the drivers and of `simd`, in `relblocks` with
      the commits it explains, and into that of `tessera-capi` and into
      `docs/kernels.md` here. Check: `RUSTDOCFLAGS=-Dwarnings cargo doc
      --locked --no-deps`, `-p relkernels` there and `-p tessera-capi`
      here
- [ ] 4.3 Close the change: delete its folder; the entry leaves the
      roadmap; the runs cited are copied to `docs/benchmarks/`; a
      finding without a decision goes to "Not placed".
      Check: `.github/scripts/check-specs.sh`; no line of the roadmap
      names `whole-word-decisions`
- [ ] 4.4 Open the last pull request here, with the outcome under
      Decision as `CONTRIBUTING.md`, "Closing a change", asks. Check: as
      in 2.7