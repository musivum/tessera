Each task is one commit that builds and passes its checks alone, in
the repository the group names. A task marked "Maintainer" is one
where the maintainer creates, publishes or owns something outside
the repositories.

## 1. The proposal

- [x] 1.1 The proposal, the design and the tasks, reviewed by Codex and
      Fable and approved by the maintainer. Check: `openspec validate
      pmu-own-repository --strict`; `.github/scripts/check-specs.sh`

## 2. musivum/pmu: the history

- [x] 2.1 Maintainer: create `musivum/pmu`, public and empty.
- [x] 2.2 The import: `git filter-repo` over a fresh clone of
      Tessera's `main`, as the design shows, pushed as the first
      `main`; then `main` takes only pull requests with CI green. The
      crate is frozen in Tessera from here to 5.3. Check: the last
      tree without `openspec/` equals `git rev-parse
      <source>:tools/pmu`, its `openspec/specs/pmu` equals Tessera's;
      each earlier commit compared with its source's by
      `.git/filter-repo/commit-map`; authors and dates kept.

## 3. musivum/pmu: a crate of its own

One pull request into `main`, CI green on it.

- [x] 3.1 The manifest stands alone: the edition, the least Rust version
      1.98.1, the lints and the dependencies' versions copied from
      Tessera's workspace; `repository` naming `musivum/pmu`; an
      `include` list of the crate's own files; `rust-toolchain.toml`,
      `clippy.toml`, `Cargo.lock`. Check: `cargo test --locked
      --all-features`; `cargo test --locked --release --all-features`;
      `cargo clippy --locked --all-targets --all-features -- -D
      warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --locked
      --all-features --no-deps`; `cargo publish --dry-run --locked`;
      `cargo package --list --locked` names no file of `openspec/` or
      `.github/`
- [x] 3.2 CI: Tessera's job `pmu` ported, its commands word for word,
      `-p pmu` too, as the contract's checks name them; the tests in
      release too; fmt, the documentation, the least Rust version and
      the latest stable, `cargo audit` weekly and on changes of the
      dependencies; actions pinned by commit. Check: CI on the pull
      request, every runner's step in its log
- [x] 3.3 The capability rewritten for this repository: the spec's links
      and each "Verified by" to the paths of the tests, the commands of
      the workflow unchanged; the design's section on the package and
      its files; `openspec/config.yaml`; a roadmap with the entry for
      x86-64 Linux on hardware, Tessera's two findings about the crate
      that wait for a decision, and a copy of its finding about OpenSpec
      1.14.3, whose version this repository pins too; the design's least
      Rust version no longer following Tessera's. Check: `openspec
      validate --all --strict`
- [x] 3.4 The checks of the specs: `check-specs.sh` and
      `check-contracts.sh` ported, Tessera's own rules taken out, the
      rule for links aimed at `src/`, `tests/` and `examples/`; their
      job in CI; `CONTRIBUTING.md` and `AGENTS.md`. Check:
      `.github/scripts/check-specs.sh`; the same with a link to a
      missing item, which fails; CI
- [x] 3.5 The README says where the crate came from, that the commits
      of the import build only in Tessera's workspace, and how a
      version is chosen; `CHANGELOG.md` opens with 0.1.0. Check:
      `cargo publish --dry-run --locked`;
      `.github/scripts/check-specs.sh`
- [x] 3.6 Maintainer: the pull request of 3.1 to 3.5 merged.

## 4. The contract, then the first version

- [x] 4.1 Tessera's PR 1: `openspec/specs/pmu/contract.md` removed; the
      design of `pmu` says where the crate's rules are kept. Nothing
      else. Check: `SPECS_BASE=origin/main
      .github/scripts/check-specs.sh`, which warns of the removed
      contract; CI
- [x] 4.2 Maintainer: the name `pmu` checked free on crates.io; the
      tag `v0.1.0` signed and pushed; `cargo publish --locked` by hand
      with a token revoked afterwards. Check: `cargo search pmu` lists
      0.1.0; its page on docs.rs builds
- [x] 4.3 musivum/pmu: `release.yml`, on a tag `v*`: the tag against
      the manifest's version and CI's result on the tagged commit,
      then trusted publishing in the environment `release`, the job
      alone with `id-token: write` and `contents: read`. Check: the
      workflow parses; a run on a tag that names another version stops
      before publishing
- [x] 4.4 musivum/pmu: `cargo-semver-checks` in CI against the
      published 0.1.0, with default and all features. Check: CI; a
      removed public item fails it on a branch never merged
- [ ] 4.5 Maintainer: trusted publishing set for `musivum/pmu`,
      `release.yml` and `release`; the environment `release` open to
      tags `v*` alone; the organization's team added as an owner of the
      crate.

## 5. Tessera: the crate from crates.io

Tessera's PR 2, after 4.2.

- [x] 5.1 This change's folder. Check: `openspec validate
      pmu-own-repository --strict`; `.github/scripts/check-specs.sh`
- [x] 5.2 The links of `bench/clickbench/README.md` and
      `crates/tessera-capi/benches/README.md` to the crate go to its
      repository. Check: `.github/scripts/check-specs.sh`
- [ ] 5.3 The close, after the maintainer approves the outcome, in one
      commit whose message says why it is not split: the workspace names
      `pmu = "0.1"`, loses the member and the dependencies `libc` and
      `perf-event-open-sys`, with `Cargo.lock`; `tools/pmu` deleted; the
      job `pmu` and the two lines of `make rust-check` removed;
      `openspec archive pmu-own-repository`, which retires the
      capability, then `openspec/specs/pmu/` and the archive's folder
      deleted; the list of tools in `CONTRIBUTING.md`; the roadmap
      without `pmu-on-crates-io` and `pmu-on-x86-linux`, their lines in
      its index and every mention of them, and without its two findings
      about the crate, its finding about OpenSpec 1.14.3 kept; its
      mentions of `tools/pmu` naming the crate. Check: `make
      rust-check`; `.github/scripts/check-specs.sh`; `git grep
      'tools/pmu'` finds only the fixture of
      `tools/tessera-pgtool/src/snapshot.rs`; CI
