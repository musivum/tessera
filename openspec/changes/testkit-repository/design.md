## Context

`crates/alloc-count` (93 lines) and `crates/tessera-testing` (249
lines) are members of Tessera's workspace with `publish = false`.
Seven commits touched them, all by the maintainer, and neither was
ever moved. The crates that use them name them as dependencies of
their tests: `alloc-count` by its path, under
`[target.'cfg(count_allocations)'.dev-dependencies]`, and
`tessera-testing` through the workspace. `pmu` left Tessera the same
way a day before; this change repeats its steps where they fit and
drops those of a published crate.

## Goals / Non-Goals

**Goals:**

- One copy of each crate, used by Tessera now and by
  `musivum/relblocks` next.
- The history of both crates kept.
- No change to what Tessera publishes or ships.

**Non-Goals:**

- Publishing the crates, versions, tags or a changelog.
- OpenSpec in the new repository: the crates promise nothing to users
  outside the organization.
- Moving `relhash`, `relspill` or `relkernels`.

## Decisions

### The whole

```
musivum/testkit                       musivum/tessera
  crates/alloc-count  ──git, tests──▶   relspill, pg-regex,
                                        tessera-capi, tessera-parquet
  crates/edgecases    ──git, tests──▶   relkernels, tessera-kernels,
                                        tessera-capi
```

Cargo finds a package by its name anywhere in a git repository, so
one entry of a repository serves both crates. `Cargo.lock` holds the
commit; `cargo update -p edgecases` moves both crates at once, since
they share the source.

### History

`git filter-repo --path crates/alloc-count --path
crates/tessera-testing` over a fresh clone of Tessera's `main` keeps
the seven commits with their authors and dates. A dry run gave last
trees equal to Tessera's. The paths stay as they were, so the new
repository's layout is Tessera's `crates/<name>`, which `relblocks`
will share. The imported commits build only in Tessera's workspace:
their manifests inherit from a workspace they do not hold.

The root commit is pushed as `main`, and the other six come in the
first pull request, as for `pmu`. The crates are frozen in Tessera
from the import to the switch.

### The repository

- A root `Cargo.toml` with the workspace: `crates/*` as members; the
  edition 2024; the least Rust version 1.98.1 with
  `rust-toolchain.toml`, the compiler of Tessera and of `relblocks`;
  `license = "BSD-2-Clause"`; `publish = false`; `proptest` as
  Tessera's workspace names it; the lints of Tessera's workspace with
  `clippy.toml`, which the code already keeps. Not the check of
  `cfg(count_allocations)`: no crate here reads it.
- The rename is a commit of its own: `git mv` of the folder, the
  package's name, and the documentation that says "the Tessera
  crates".
- `LICENSE`, a README that says what each crate is for, how to depend
  on it, and that the imported commits build only in Tessera, and
  short `CONTRIBUTING.md` and `AGENTS.md`, as in `musivum/pmu`.
- CI, one job on `ubuntu-24.04`: `cargo fmt --check`, Clippy over all
  targets with warnings as errors, the tests, the documentation with
  warnings as errors; actions pinned by commit. `alloc-count` has
  two tests; `edgecases` is checked by the tests of its users.
- Settings: merges by rebase only. The ruleset of `main` (a pull
  request, the CI job required, a linear history, no deletion, no
  force push) comes after the second pull request: the imported
  commits of the first cannot pass a CI that does not exist yet.

### The form of the dependency

Tessera's workspace names
`{ git = "https://github.com/musivum/testkit" }` for both crates, with
no `rev`: the lock pins the commit, the jobs of CI that do not pass
`--locked` leave the lock as it is, and a `rev` would be a second pin
to keep in step.

Refused: git submodules. They pin a second time, beside the lock, and
ask every clone and every checkout of CI to fetch them. Refused:
publishing the crates. It would promise an API no user outside the
organization needs, and `alloc-count` is taken on crates.io.

### Tessera's side, in two pull requests

PR A changes the words of the rule "Free of Tessera and of PostgreSQL"
of `pg-regex`'s contract, and nothing else. The new words hold before
and after the switch. The check of contracts lets a rule's words
change only in a pull request of contracts and designs alone; it warns
of it, and the maintainer decides by the merge.

PR B comes after `musivum/testkit` holds `edgecases` and PR A is
merged. Its first commit is this change's folder; the second makes the
switch; the third closes the change. The switch cannot be split: the
tests build only once the dependency, the imports and the deletion
agree. Almost all of it is renamed imports and deleted lines.
`cargo fmt` moves the imports of `edgecases` to their sorted place.

The designs of `relspill` and `relkernels` change in PR B, not in A:
the design of `relspill` names `crates/alloc-count/` among its files,
and the check fails when a named file is gone, so the name leaves with
the folder.

## What we do not do

- A copy of either crate in `relblocks`.
- A check in Tessera that the two crates stay free of warnings: their
  own CI does it.
- Moving the lines of `.cargo/mutants.toml` that name mutants by line:
  the imports that change sit in the modules of tests, below every
  excluded line.

## Decisions of the maintainer

- 2026-12-21: the crates leave for `musivum/testkit`, one workspace,
  unpublished, taken as git dependencies of tests.
- 2026-12-21: `tessera-testing` is renamed `edgecases`.
- 2026-12-21: the license is BSD-2-Clause.

## Risks / Trade-offs

- [GitHub unreachable with an empty Cargo home] → every build of the
  workspace fails, the library's too, as with crates.io. rust-cache
  keeps `~/.cargo/git` in CI.
- [A break in `musivum/testkit`] → it shows only when Tessera moves its
  lock, in the pull request that moves it.
- [The container of the Greengage suites] fetches over the network as
  it does for crates.io; not tried with GitHub before PR B's CI.

## Migration Plan

1. The maintainer approves this change on PR B's branch.
2. `musivum/testkit` is created; its first pull request holds the
   history, its second the workspace; then its ruleset.
3. PR A in Tessera, merged.
4. PR B in Tessera, CI green, merged.

Going back is one revert of PR B: the crates return as members.
