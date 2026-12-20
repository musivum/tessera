## Why

The crate `pmu` counts four numbers of one thread from the processor's
counters. It was made to stand alone: its contract keeps it free of
Tessera, and CI already packs it and tests it as the only package. It
still lives in Tessera's repository, and that costs its users and its
fixes:

- It is not on crates.io. Another program can take it only as a git
  dependency on Tessera's repository: 33 MiB of packed history for a
  crate of about 2 000 lines of Rust.
- A fix of the crate goes through a pull request of Tessera, whose CI
  runs 42 jobs for it, PostgreSQL's builds among them, for code that
  needs three runners and no PostgreSQL.
- The crate's version, 0.1.0, follows its own API, but nothing
  publishes it, tags it or says what a new version promises.

The organization that now holds Tessera, musivum, is meant for parts
of batch executors of several databases, Tarantool's among them, and
`pmu` is the first part to leave Tessera. The change takes up the
roadmap's entry `pmu-on-crates-io`. The maintainer decided on
2026-12-20 to give the crate a repository of its own, to keep its
history, to keep OpenSpec in it, and to version it by SemVer.

## What Changes

- A new repository, `musivum/pmu`, holds the crate with its history
  from Tessera: the commits that touched its three places in turn,
  `tools/tessera-pmu`, `crates/pmu` and `tools/pmu`, and those of its
  spec and of the change that made it.
- The new repository keeps OpenSpec: the capability `pmu`, with its
  spec, design, contract and the listing of its public API, checked in
  its CI by ports of Tessera's `check-specs.sh` and
  `check-contracts.sh`. It has rules of work of its own, short, in its
  `CONTRIBUTING.md`.
- Its CI runs today's job of the crate alone, on the same three
  runners, and adds the documentation, the least Rust version beside
  the latest stable one, the specs, an audit of the dependencies and,
  once a version is published, `cargo-semver-checks`. A workflow of
  releases publishes a tag `v*` through crates.io's trusted
  publishing, from the second version on.
- `pmu` 0.1.0 is published on crates.io. The first publishing is done
  by hand by the maintainer: trusted publishing can only be set for a
  crate that exists.
- Versions follow SemVer, from 0.1.0, as for every library crate
  musivum publishes. 1.0 comes once users outside Tessera rely on the
  API. A higher least Rust version does not count as a break. The
  changelog is kept by hand.
- **BREAKING** for Tessera's workspace only: `tools/pmu` leaves, and
  Tessera's three users of the crate take it from crates.io. Tessera's
  specs lose the capability `pmu`, its CI the job `pmu`, its `make
  rust-check` the crate's two lines, its workspace the dependencies
  `libc` and `perf-event-open-sys`.
- The roadmap's entry `pmu-on-crates-io` is done. The entry
  `pmu-on-x86-linux` and the findings about the crate that wait for a
  decision move to the new repository's roadmap.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pmu`: every requirement leaves Tessera's specs. They go on in
  `musivum/pmu`, the same promises with the paths of that repository.

## Impact

- Code: `tools/pmu` is deleted. The workspace's `Cargo.toml` loses the
  member and names `pmu` by its version on crates.io; `Cargo.lock`
  follows. `crates/tessera-capi` (its benchmarks),
  `tools/pg-regex-check` and `tools/tessera-clickbench` keep their
  manifests: they take the workspace's dependency.
- CI and checks: the job `pmu` of `.github/workflows/ci.yml`, two
  lines of `make rust-check`.
- Specs: `openspec/specs/pmu/` (spec, design, contract,
  `public-api.txt`) leaves. The design of `pg-regex` names the crate,
  which stays true.
- Documents: the list of tools in `CONTRIBUTING.md`, the links to the
  crate in `bench/clickbench/README.md` and
  `crates/tessera-capi/benches/README.md`, the roadmap's mentions of
  `tools/pmu`.
- No public header, setting or SQL suite changes.
- Outside Tessera: the repository `musivum/pmu`, the crate `pmu` on
  crates.io and its owners, the maintainer's token for the first
  publishing.
