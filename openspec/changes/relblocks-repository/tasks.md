Each task is one commit that builds and passes its checks alone, in
the repository its group names. A task marked "Maintainer" is one
where the maintainer creates, merges, publishes or owns something
outside the commits.

## 1. The proposal

- [x] 1.1 The proposal, the design, the tasks and the deltas that
      remove the three capabilities, reviewed by Codex and Fable.
      Check: `openspec validate relblocks-repository --strict`;
      `.github/scripts/check-specs.sh`
- [x] 1.2 Maintainer: the proposal approved, and the Open Questions
      of the design answered.

## 2. musivum/relblocks: the history

- [x] 2.1 Maintainer: `musivum/relblocks` created, public and empty,
      merges by rebase only.
- [x] 2.2 The import: `git filter-repo` over a fresh clone of
      Tessera's `main`, as the design shows, pushed as the first
      `main`. The crates are frozen in Tessera from here to the close.
      Check: the last trees of `crates/relhash`, `crates/relspill`,
      `crates/relkernels` and of the three capabilities equal
      `git rev-parse <source>:<path>` of Tessera; each earlier commit
      against its source by `.git/filter-repo/commit-map`; authors
      and dates kept.
- [x] 2.3 In Tessera, `mutants.yml` dispatched with each of the
      packages `relhash`, `relspill` and `relkernels`: every mutant of
      the crate, AVX2's too, judged by its own tests alone. Check: the
      mutants they miss listed, for 3.1

## 3. musivum/relblocks: a workspace of its own

One pull request into `main`, CI green on it.

- [x] 3.1 The workspace: the root `Cargo.toml`, with what the crates
      inherited from Tessera's; each crate's own version, and
      `relhash` by path and version; `rust-toolchain.toml`,
      `clippy.toml`, `Cargo.lock`, `.gitignore`; `license =
      "BSD-2-Clause"` and `LICENSE` at the root and in each crate;
      `repository` naming `musivum/relblocks`; `Makefile` with
      `rust-check` and `rust-loom` over the crates, the line the
      contract of `relhash` names word for word; `.cargo/mutants.toml`
      and `.cargo/mutants-avx2.toml` with the crates' entries and the
      crates alone as packages of tests; for each mutant of 2.3, a test
      of its crate, or an exclusion with its reason and an entry of the
      roadmap of 3.3. Check: `make rust-check`;
      `make rust-loom`; `cargo publish --dry-run --locked -p relhash`;
      `cargo package --list --locked` of each crate names its
      `LICENSE` and no file of `openspec/` or `.github/`; `cargo
      mutants --list` of each crate, with both configurations, gives
      here what it gives in Tessera before this task's exclusions, and
      after them the difference is those exclusions alone
- [x] 3.2 CI: Tessera's jobs `relhash`, `relspill` and `relkernels`
      and `miri-big-endian`, their commands word for word; the crates'
      share of the jobs `rust`, `loom`, `kani` (its names, `pipefail`,
      limits and check of covers), `miri` and `rust-asan`, both
      architectures; `TESSERA_REQUIRE_SIMD` where the vector code is
      tested; no filter of documents; `fuzz.yml` with the targets of
      `relhash` and `relspill`, run on a pull request that changes
      them and by hand, failing when it runs fewer targets than
      `cargo fuzz list` names or none, its run named by its seconds a
      target; `nightly.yml` running them each night;
      `mutants.yml` with its AVX2 job; the latest stable Rust beside
      the pinned 1.98.1; `cargo audit` weekly and on changes of the
      dependencies; actions pinned by commit. Check: CI on the pull
      request, every job in its log, the fuzz targets among them; on a
      branch never merged, a mutant of `relhash` that its tests catch
      is caught by `mutants.yml`, and one of `relkernels`'s AVX2 code
      by its AVX2 job
- [x] 3.3 The capabilities for this repository: the links to Tessera's
      capabilities and files aimed at Tessera's repository; Tessera's
      tests out of the "Verified by" of the 31 scenarios that keep a
      test of the crate; the rows of 70 words in the test of "Rows of
      more than 64 words appended by partition"; the clauses on the
      host's work out of "Pointers to the payload of one record", "A
      partition taken alone" and "A source of the host that cannot
      give";
      "Values longer than a chunk" and "Records of another kind" out of
      `relspill`'s spec, and "Any bytes, a bounded read" saying that a
      read gives a block's kind and that the checks of a chunk of
      columns are calls the caller makes; Tessera's files out of each
      design's `## Files`; the designs of `relspill` and
      `relkernels` without their refusals to publish, `relspill`'s
      spec without its words on Tessera's workspace, and the links of
      the designs and the crates' READMEs to `relhash` aimed here;
      each design names the commit of Tessera that made its crate;
      `openspec/config.yaml`; a roadmap with the entries
      `relkernels-for-tarantool` and `relhash-counts-boundary` and
      Tessera's findings about a crate alone. Check: `openspec
      validate --all --strict`; every test a "Verified by" names is
      one of this repository, the scenarios of `review only` kept
- [x] 3.4 The checks of specs: `check-specs.sh` and
      `check-contracts.sh` as `pmu` ported them, the rule for links
      aimed at `crates/`; `check-trust.sh`, `check-masks.sh` and
      `test-check-trust.sh` as they are, both scripts called by
      `check-specs.sh`; `test-check-masks.sh`; their job in CI. Check:
      `.github/scripts/check-specs.sh`, and in a clean clone; the same
      with a link to a missing item, which fails;
      `.github/scripts/test-check-trust.sh`;
      `.github/scripts/test-check-masks.sh`, with a mask defined in
      `relspill`, which fails; `.github/scripts/test-check-contracts.sh`
- [x] 3.5 `README.md`, `CONTRIBUTING.md` and `AGENTS.md` at the root:
      what each crate is for, the import's commits that build only in
      Tessera and the hashes they cite, the checks before a push,
      versions and releases, a break of `relhash` released with the
      other two, a mirrored layout as part of the API, working with
      Tessera over a local patch; each crate's README links to its
      design here; each crate's `CHANGELOG.md` opens with 0.1.0.
      Check: lines of 72 columns; `cargo publish --dry-run --locked -p
      relhash`
- [x] 3.6 Maintainer: the pull request merged; then the ruleset of
      `main`: a pull request, the jobs that run on every pull request
      required, a linear history, no deletion, no force push.

## 4. The contracts

- [x] 4.1 `relblocks`, a pull request of contracts and designs alone:
      "The masks of rows are the crate's" narrowed to the crates of
      `relblocks`; "One owner for each rule of a spill" narrowed to
      `relspill`'s machines, which take every decision of a spill,
      with its review; the reviews of "No cost to Tessera" over two
      checkouts of `relblocks` at one revision of Tessera; the
      forecasts of `relhash` and `relspill` without the halves of their
      entries that name Tessera's parts, those of `relkernels` whole.
      Check: its check of contracts, which warns
      of the changed rules; CI
- [x] 4.2 Tessera's PR A, of contracts and designs alone, from `main`
      and holding no file of this change: the three contracts deleted;
      `openspec/specs/hash-table/contract.md` with "References checked
      by the crate" over Tessera's code, its exceptions and its review
      word for word, and the masks of rows over Tessera's crates and
      the C API, checked by `check-masks.sh`, the tests of the
      conversion in `tessera-capi` and the layout probes;
      `openspec/specs/spill-format/contract.md` with "One owner for
      each rule of a spill" over the nodes, the planners and the
      runtime, whole, with its review; each with the forecasts' entries
      that name its parts; the designs of the three crates say where
      their rules are kept. Check: `SPECS_BASE=origin/main
      .github/scripts/check-specs.sh`, which warns of the removed
      contracts; CI
- [x] 4.3 Maintainer: 4.1 merged, then PR A.

## 5. The scan of relhash in pieces

- [x] 5.1 `relblocks`, a pull request: the open change
      `relhash-scan-pieces` with the requirement "The passes over a
      whole table in pieces" from `bounded-rust-calls`, its scenarios
      naming the tests of the passes already made, its scenario that
      joins the passes and the scan split in three: the pieces against
      their model, and, pending, each pass in one call against its
      pieces, which no test compares, and the scan; its scenario of a
      cursor no pass wrote with the errors the code gives; the task of
      the scan that stops at the end of
      a chunk with its proof, from `bounded-rust-calls`'s 5.3; the
      close that writes its decisions into `relhash`'s design and the
      roadmap's entry for a crossed boundary of `relhash`. Check:
      `openspec validate relhash-scan-pieces --strict`;
      `.github/scripts/check-specs.sh`
- [x] 5.2 Maintainer: the pull request merged.

## 6. The first versions

- [x] 6.1 Maintainer: `fuzz.yml` run by hand for 3600 seconds a
      target on the commit to publish; `mutants.yml` dispatched for
      each crate there, AVX2's too. Check: no finding in the fuzzing's
      log; the mutants that 2.3 found missed are caught, or excluded
      by 3.1
- [x] 6.2 Maintainer: the names checked free on crates.io and the
      three packed by `cargo publish --dry-run --locked --workspace`;
      `cargo publish --locked -p relhash` by hand; once crates.io lists
      it,
      `relspill` and `relkernels` packed again against it and
      published; the tags `relhash-v0.1.0`, `relspill-v0.1.0` and
      `relkernels-v0.1.0` signed and pushed on the published commit;
      the token revoked. Check: `cargo search` lists each at 0.1.0;
      their pages on docs.rs build; each downloaded package names the
      tagged commit in its `.cargo_vcs_info.json`, and its files but
      the manifest and those Cargo adds equal its folder's at the tag,
      the fuzz crate aside
- [x] 6.3 `relblocks`: `release.yml` on a tag `<crate>-v*`: the crate
      from the tag against the list of three, its version by `cargo
      metadata` against the tag, the commit on `main`, CI passed on it,
      for `relhash` or `relspill` a run of `fuzz.yml` by hand of 3600
      seconds a target or more passed on it, read from the run's title,
      which `fuzz.yml` sets to its seconds, and for `relspill` or
      `relkernels` the crate packed against the lowest `relhash` it
      accepts from crates.io alone; then trusted publishing in the
      environment `release`, the job alone with `id-token: write` and
      `contents: read`. Check: the workflow parses; on a fork, runs on a
      tag of another version, of an unknown crate, of a commit off
      `main`, of a commit without CI's pass, without the fuzzing or with
      a shorter one, and of `relspill` naming a `relhash` not published,
      each stop before publishing
- [x] 6.4 `relblocks`: `cargo-semver-checks` in CI for each crate
      against its published version, with default features, all and
      none; the three packed together, so that a crate builds against
      the `relhash` of its commit; each of the other two packed alone
      against the lowest `relhash` it accepts, when crates.io has it.
      Check: CI; a removed public item
      fails it on a branch never merged; a branch never merged that
      raises `relhash` to 0.2.0 and the other two with it, the locks
      of both fuzz crates too, passes
- [ ] 6.5 Maintainer: 6.3 and 6.4 merged; trusted publishing set for
      each crate, for `musivum/relblocks`, `release.yml` and `release`;
      the environment open to tags `*-v*` alone; a ruleset of tags
      `*-v*` that lets only the maintainers create, move or delete
      them; the organization's team an owner of each crate.

## 7. Tessera: the crates from crates.io

Tessera's PR B, after 6.2, from the `main` that holds PR A.

- [x] 7.1 This change's folder. Check: `openspec validate
      relblocks-repository --strict`; `.github/scripts/check-specs.sh`
- [x] 7.2 `tessera-capi`: a test of a merge that stops for a chunk,
      then for a larger index, then ends, through the C API; the
      scenario of `hash-table` names it in place of `relhash`'s test;
      beside the marks of `relspill`'s "Values longer than a chunk" and
      "A partition taken alone" in `test/sql/join.sql`, those of
      `spill-format`'s "Values longer than a chunk read back" and "A
      partition joined alone", with `test/expected/join.out`; the
      delta of `spill-format` names the marks in place of `pending`;
      the safety comment of `tess_spill_columns_append_partitioned`
      allowing a chunk that is gone, a null base, which the host
      refuses with its reason;
      `spill-format`'s design saying that a wide value of the join's
      inner side gets a chunk of its own.
      Check: `cargo test --locked -p tessera-capi`; `make
      installcheck`; `openspec validate relblocks-repository --strict`;
      `.github/scripts/check-specs.sh`
- [ ] 7.3 `check-specs.sh` leaves alone a link that starts with
      `https://`, but for a link to `musivum/relblocks` at a tag or a
      commit when `RELBLOCKS` names a checkout: its file and its
      requirement are looked for there, at that revision;
      `test-check-specs.sh` with such a link that resolves, one whose
      requirement is only at another revision, and a broken local one;
      its job in CI. Check:
      `.github/scripts/test-check-specs.sh`;
      `.github/scripts/check-specs.sh`
- [ ] 7.4 The links of the specs and designs of `hash-table`,
      `spill-format`, `aggregate`, `table-memory`, `string-bytes`,
      `parquet-fdw`, `greengage` and `regexp-functions`, of `docs/`,
      of the C headers and of the open changes to a crate's files and
      requirements point to `musivum/relblocks` at the tags of 0.1.0,
      each long link on a line of its own with a label of one word;
      no `## Files` of a
      capability that stays names a file of a crate. Check:
      `RELBLOCKS=<checkout> .github/scripts/check-specs.sh`
- [ ] 7.5 The probes of `kernels_layout.h`: every constant and struct of
      `spill.h` and `table.h` that mirrors a crate listed; for each one
      the probes miss, such as `TESS_BUILD_COUNTER_WORDS` and the fields
      of `TessSpillEntry`, a kind of `tess_table_layout` or of the
      spill's probe, reported by `tessera-capi`, with the size and
      alignment of every type and the offset of every field, but of
      opaque buffers of state and `TessBuildParticipant`; the
      headers and the tests of the C API; the scenarios of the two
      layout requirements of this change's deltas name a test of the C
      API that gives the comparison of the kernels' module one changed
      value at a time, a constant, a size, an alignment and an offset.
      Check: `cargo test --locked -p tessera-capi`; `make install` and
      `make installcheck`; on a branch never merged, each new probe with
      its value changed, and one type with its alignment alone changed,
      built and installed, fails the load
- [ ] 7.6 `--base-relblocks DIR --candidate-relblocks DIR`, both or
      neither, in `tessera-pgtool`'s snapshot, given by `tessera-bench`
      for its programs, counts, `--disasm` and `--module`, and by
      `tessera-ab`: after a side's snapshot, or its duplicate for one
      revision of Tessera, its checkout's tracked files under
      `relblocks/` and the same `[patch.crates-io]` of the three
      crates; Cargo updates the snapshot's lock for the three crates
      alone; the hashes and the comparison of the sides over the
      result; the checkouts' revisions beside the run's; the tool
      fails unless `cargo metadata` finds each crate where its side
      names it; the README of the benchmarks and `docs/measuring.md`.
      Check: `cargo test --locked -p tessera-pgtool -p tessera-bench
      -p tessera-ab`, over a fixture workspace that takes a crate from
      a directory source as from a registry: two checkouts that differ
      give sides that differ, and swapped give them swapped; a crate
      from crates.io, from a path elsewhere, from a patch of a parent
      folder's configuration, an unused patch, two checkouts of
      different versions and a change of the lock beyond the three
      crates each refuse
- [ ] 7.7 The open changes' tasks for two repositories:
      `bounded-rust-calls` without its task 5.3 and its close's words on
      `relhash`, its 5.4 after a release of `relhash` with the scan and
      the question of the scan's model, its 5.6 over a base counted
      again, its delta's link to the requirement in
      `relhash-scan-pieces` at a commit and a task that aims it at a
      release, checked with `RELBLOCKS`, and its copy of `hash-table`'s
      "The C API over the crate" with this change's words;
      `relhash-prefetch-by-size` and `whole-word-decisions` with their
      pull requests of `relblocks`, their releases and the two checkouts
      of each measurement, and its design's path of `relhash`'s contract
      aimed at `relblocks`. Check: `openspec validate --all --strict`;
      `RELBLOCKS=<checkout> .github/scripts/check-specs.sh`
- [ ] 7.8 The close, in one commit whose message says why it is not
      split, made on the machine and pushed only after 7.10's approval:
      the workspace takes `relhash`, `relspill` and `relkernels` from
      crates.io and loses the members, with `Cargo.lock` and
      `crates/tessera-parquet/fuzz/Cargo.lock`; the three folders
      deleted; the jobs `relhash`, `relspill`, `relkernels` and
      `miri-big-endian`, the crates' lines of `kani`, `miri`, `make
      rust-check` and `make rust-loom`, their targets of `fuzz.yml`, the
      AVX2 job of `mutants.yml` with `.cargo/mutants-avx2.toml`, their
      entries of `.cargo/mutants.toml`, `check-trust.sh` and its test,
      their exclusions in `check-masks.sh` and
      `.github/sanitizer-sites.txt`; `TESSERA_REQUIRE_SIMD` of `ci.yml`
      and `mutants.yml`; the calls of `check-trust.sh` in
      `check-specs.sh` and of its test in `ci.yml`; the check of the
      crates of `tessera-parquet` expecting `datum-arrow` alone of the
      workspace's, its one use of `relkernels` kept, with its comment
      and the words of `parquet-fdw`'s contract around its item; the
      three crates named in `check-entry-points.sh`, with a case of
      `test-check-entry-points.sh` of an object of `relhash` and no
      folder of it; the headers of `check-specs.sh`, `check-masks.sh`
      and `fuzz.yml`, the messages that contracts name kept; the marks
      of `relspill` in `test/sql/join.sql` and
      `test/sql/spill_damage.sql` and their expected files;
      `bounded-rust-calls` without its delta of `relhash`; `openspec
      archive relblocks-repository`, which retires the three
      capabilities, then their folders and the archive's deleted;
      `README.md`, `CONTRIBUTING.md` and `docs/testing.md` on where the
      crates are tested, and the work over a local patch; the roadmap as
      the design says. Check: `make rust-check`; `make rust-loom`; the
      fuzz build of `tessera-parquet` with its lock;
      `SPECS_BASE=origin/main RELBLOCKS=<checkout>
      .github/scripts/check-specs.sh`;
      `.github/scripts/check-entry-points.sh` over the release libraries
      `make` builds, and its test; before the deletion, each crate's
      tracked files against its folder in `relblocks` at its tag differ
      only in the manifest, the README, the license, the changelog and
      the tests of 3.1 and 3.3, each listed in the outcome;
      `tessera-bench --base HEAD~1 --disasm --same-crate
      relhash=relhash`, over every benchmark program and `sort`,
      `table_passes` and `count_filters` by name, and with `--module
      nodes` and `--module kernels`, finds the same machine code; the
      lock's difference is the three crates alone; with
      `--base-relblocks` and `--candidate-relblocks` over two checkouts
      of `relblocks`, a count, a `--disasm` of the programs and of
      `--module kernels`, and a `cargo ab` of one family pass, and a
      count over a checkout whose version Tessera does not accept fails;
      `git grep -E 'crates/(relhash|relspill|relkernels)'` finds only
      links to `musivum/relblocks`, the paths of a checkout in the
      documents of the local patch, in the snapshots' code and its
      fixtures, the frozen plan and the fixture of
      `test-check-entry-points.sh`; CI after the push
- [ ] 7.9 Before 7.8 is pushed: PR B opened with 7.1 to 7.7, its
      description with the outcome under Decision as "Closing a
      change" asks, and the checks of 7.8 run on the machine. Check:
      every item points to a test, a command or the id of a run
- [ ] 7.10 Maintainer: the outcome approved; then 7.8 pushed, its
      checks run again if `main` moved, CI green, and PR B merged.
