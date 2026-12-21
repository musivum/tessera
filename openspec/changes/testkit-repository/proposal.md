## Why

Two crates of Tessera exist only for tests:

- `alloc-count`, the system's allocator counting each thread's
  allocations, for tests that show a call allocates nothing. The tests
  of `relspill`, `pg-regex`, `tessera-capi` and `tessera-parquet` link
  it under `cfg(count_allocations)`.
- `tessera-testing`, the strategies of property tests over `proptest`,
  which lean to the edges where integer code and batches break, and a
  runner that keeps a failing case beside its test. The tests of
  `relkernels`, `tessera-kernels` and `tessera-capi` use it.

The crates of Tessera meant for use outside it are leaving for
repositories of their own in the organization musivum: `pmu` has left,
and `relhash`, `relspill` and `relkernels` are next. Their tests need
these two crates, and so do Tessera's. A copy in each repository would
drift apart.

The maintainer decided on 2026-12-21:

- the two crates get a repository of their own, `musivum/testkit`, one
  Cargo workspace, and are never published;
- the repositories that use them take them as git dependencies of
  their tests, pinned by `Cargo.lock`, not as git submodules;
- `tessera-testing` is renamed `edgecases`; `alloc-count` keeps its
  name;
- their license is BSD-2-Clause.

## What Changes

- A new repository, `musivum/testkit`, holds both crates with their
  history from Tessera, in one workspace, under BSD-2-Clause. Its CI
  checks their form, Clippy, tests and documentation. It publishes
  nothing and has no versions or tags.
- `tessera-testing` becomes `edgecases` in the new repository.
- Tessera's workspace takes both crates from `musivum/testkit` as git
  dependencies. The seven manifests that use them inherit them from
  the workspace, the tests import `edgecases` in place of
  `tessera_testing`, and `crates/alloc-count` and
  `crates/tessera-testing` are deleted.
- The rule "Free of Tessera and of PostgreSQL" of the contract of
  `pg-regex` says `alloc-count` in place of "the workspace's
  `alloc-count`". The words of a rule change only in a pull request of
  contracts and designs alone, so this goes first, by itself.
- The texts that name the crates or their paths follow:
  `docs/testing.md`, the designs of `relspill` and `relkernels`, and
  comments of `ci.yml` and `.cargo/mutants.toml`.

Not in this change:

- The move of `relhash`, `relspill` and `relkernels` to
  `musivum/relblocks`, a change of its own.
- Publishing either crate.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Neither crate has a capability, and no requirement names them.
The change declares `skip_specs: true`.

## Impact

- Tessera: `Cargo.toml`, `Cargo.lock`, the manifests of `relspill`,
  `pg-regex`, `tessera-capi`, `tessera-parquet`, `relkernels` and
  `tessera-kernels`, 29 files of tests, `.cargo/mutants.toml`,
  comments of `ci.yml`, `docs/testing.md`, the contract of `pg-regex`
  and the designs of `relspill` and `relkernels`.
- Builds: with an empty Cargo home, every build of Tessera's workspace
  fetches `musivum/testkit` from GitHub, as it fetches crates.io.
- Lints: Cargo does not show the warnings of a git dependency, so
  Tessera's Clippy no longer checks the two crates; the CI of
  `musivum/testkit` does.
- No crate Tessera publishes changes: a packed manifest leaves out a
  dependency of the tests that has no version.
- No C API, SQL behavior, setting or format changes.
