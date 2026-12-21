Each task is one commit that builds and passes its checks alone, in
the repository its group names. A task marked "Maintainer" is one
where the maintainer creates, merges or decides something outside the
commits.

## 1. The proposal

- [x] 1.1 The proposal, the design and the tasks, with `skip_specs:
      true`, reviewed by Fable. Check: `openspec validate
      testkit-repository --strict`; `.github/scripts/check-specs.sh`
- [x] 1.2 Maintainer: the proposal approved.

## 2. musivum/testkit: the history

- [x] 2.1 Maintainer: `musivum/testkit` created, public and empty,
      merges by rebase only.
- [x] 2.2 The import: `git filter-repo --path crates/alloc-count --path
      crates/tessera-testing` over a fresh clone of Tessera's `main`;
      the root commit pushed as `main`, the other six in the first pull
      request. Check: the last trees equal `git rev-parse
      <source>:crates/alloc-count` and
      `<source>:crates/tessera-testing`; each commit against its source
      by `.git/filter-repo/commit-map`; authors and dates kept.

## 3. musivum/testkit: a workspace of its own

One pull request into `main`, CI green on it.

- [x] 3.1 The workspace: the root `Cargo.toml`, `rust-toolchain.toml`,
      `clippy.toml`, `Cargo.lock`, `.gitignore`, `LICENSE`; the crates'
      manifests inherit from it. Check: `cargo test --locked`; `cargo
      clippy --locked --all-targets -- -D warnings`;
      `RUSTDOCFLAGS=-Dwarnings cargo doc --locked --no-deps`; `cargo fmt
      --check`
- [x] 3.2 The rename of `tessera-testing` to `edgecases`: the folder,
      the package's name, its documentation. Check: as 3.1
- [x] 3.3 `README.md`, `CONTRIBUTING.md`, `AGENTS.md`. Check: lines of
      72 columns
- [x] 3.4 CI: one job on `ubuntu-24.04` with the checks of 3.1, actions
      pinned by commit. Check: CI on the pull request
- [x] 3.5 Maintainer: the pull request merged; then the ruleset of
      `main`: a pull request, the CI job required, a linear history, no
      deletion, no force push.

## 4. Tessera

- [x] 4.1 PR A: the rule "Free of Tessera and of PostgreSQL" of
      `openspec/specs/pg-regex/contract.md` says `alloc-count` in place
      of "the workspace's `alloc-count`"; nothing else. Check:
      `SPECS_BASE=origin/main .github/scripts/check-specs.sh`, which
      warns of the changed rule; CI
- [x] 4.2 Maintainer: PR A merged.
- [x] 4.3 PR B, the switch, after 3.5 and 4.2: `alloc-count` and
      `edgecases` in `workspace.dependencies` as git dependencies on
      `musivum/testkit`; the seven manifests with `.workspace = true`;
      `tessera_testing` to `edgecases` in the 29 files, then `cargo
      fmt`; `crates/alloc-count` and `crates/tessera-testing` deleted
      with their members; `Cargo.lock`; in `.cargo/mutants.toml` the
      glob of `crates/tessera-testing` and its comment; the comment of
      the job `relkernels` in `ci.yml`; `docs/testing.md`; the design of
      `relspill` (its files) and of `relkernels` (the refused copy of the
      strategies). Check: `make rust-check`; the runs of CI under
      `--cfg count_allocations` (`relspill --lib`, `pg-regex --test
      alloc`, `tessera-capi`, `tessera-parquet`); `cargo publish
      --dry-run --locked` of `pg-regex` and `relkernels`, whose packed
      manifests name no crate of `musivum/testkit`; the check of
      `pg-regex`'s dependencies in `ci.yml`;
      `.github/scripts/check-specs.sh`; CI in full
- [ ] 4.4 Close the change: delete its folder; a finding without a
      decision goes to "Not placed". Check:
      `.github/scripts/check-specs.sh`; no folder of the change left
- [ ] 4.5 Open PR B, its description with the outcome under Decision
      as "Closing a change" asks. Check: every item points to a test, a
      command or the id of a run
