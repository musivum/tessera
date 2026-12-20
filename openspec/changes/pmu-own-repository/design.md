## Context

`pmu` lives in `tools/pmu`, a member of Tessera's Cargo workspace. It
inherits four things from the workspace. The first is its edition. The
second is its least Rust version, 1.98.1, which `rust-toolchain.toml`
pins. The third is its lints: no `unwrap`, `expect` or `panic` outside
tests, which `clippy.toml` allows in tests. The last is the versions of
its dependencies: `libc`, `perf-event-open-sys` and the optional
`serde`, with `serde_json` and `tempfile` for its tests. Its capability
`openspec/specs/pmu/` holds a spec of eight requirements, a design, a
contract of seven rules and a listing of its public API,
`public-api.txt`.

A PMU, a performance monitoring unit, is the part of a processor that
counts events such as retired instructions. CI checks the crate in the
job `pmu` of `.github/workflows/ci.yml`, on three runners:

- `ubuntu-24.04`: its tests as the only package, on software events,
  or on real counts where the runner has a PMU. This runner also packs
  the crate for publishing, runs Clippy for five targets and compares
  the public API with the listing on five targets.
- `ubuntu-24.04-arm`: a user the kernel refuses, then real counts.
- `macos-15`: no counters, and Rosetta refused.

`make rust-check` runs the crate's tests with `serde` and builds its
documentation with warnings denied.

Three crates of Tessera use it: the benchmarks of `tessera-capi`,
`pg-regex-check` and `tessera-clickbench`. All three take the
workspace's dependency, `pmu = { path = "tools/pmu" }`.

Tessera's `check-contracts.sh` compares the contracts of a pull
request with those of its base: a contract that is gone fails the
check, unless the pull request changes nothing but contracts and
designs (CONTRIBUTING.md, "Architecture contracts").

## Goals / Non-Goals

**Goals:**

- The new repository builds, tests, checks its specs and publishes the
  crate by itself, with no file of Tessera.
- `git log` and `git blame` of the new repository show the crate's
  whole history, from its first commit in Tessera.
- What the crate promises does not change: the same eight
  requirements, the same seven rules, the same public API.
- Tessera builds and passes its checks at every step of the move.

**Non-Goals:**

- No change of the crate's code or API. A fix found on the way is a
  pull request of the new repository, after the move.
- No common core with `pg_pmu`'s counters, whose crate is independent:
  the two count differently (one thread against a whole process) and
  share little code.
- No shared action or workflow for the specs' checks of several
  repositories, until a third repository needs them.
- No other crate of Tessera leaves in this change.

## Decisions

### The whole

```
   musivum/tessera                          musivum/pmu
   ───────────────                          ───────────
   tools/pmu ─────────┐
   openspec/specs/pmu ├─ git filter-repo ─▶ main: the history
   the change of pmu ─┘                     PR: a crate of its own,
   ci.yml, job pmu ───── ported ──────────▶   CI, specs, checks
   PR 1: contract.md removed
                                            tag v0.1.0
                                            cargo publish (by hand)
                                            release.yml, semver-checks
   PR 2: pmu = "0.1" from crates.io  ◀───── pmu 0.1.0 on crates.io
         tools/pmu, specs/pmu, job pmu
         removed; the change closed
```

The new repository comes first and holds everything before Tessera
lets anything go. Tessera then removes the contract alone, as its
check of contracts asks, and, once the crate is on crates.io, switches
to it and removes the rest.

### History

Was: the crate's commits are among Tessera's. Its code lived under
three paths in turn, `tools/tessera-pmu/`, `crates/pmu/` and
`tools/pmu/`. Its spec was made in the change
`openspec/changes/counters-on-x86-and-linux/`, whose close put the spec
in `openspec/specs/pmu/` and deleted the change's folder.

Will be: `git filter-repo` over a fresh clone of Tessera keeps these
five paths. It renames the three paths of the code to the root and
leaves the two of OpenSpec where they are:

```sh
git clone --single-branch --branch main --no-tags \
  https://github.com/musivum/tessera.git pmu
cd pmu
git filter-repo --preserve-commit-hashes \
  --path tools/tessera-pmu/ --path crates/pmu/ --path tools/pmu/ \
  --path openspec/changes/counters-on-x86-and-linux/ \
  --path openspec/specs/pmu/ \
  --path-rename tools/tessera-pmu/: \
  --path-rename crates/pmu/: \
  --path-rename tools/pmu/:
```

30 commits touch the five paths, and none is left empty: the move
`391cd95f`, which changes nothing of the code once its three paths are
one, also changed the spec's files. The commits keep their authors,
dates and messages. `--preserve-commit-hashes` keeps the hashes the
messages cite, which are Tessera's. None of the commits is signed, so no
signature is lost.

The last commit must hold what Tessera holds at the source commit. Its
tree without `openspec/` equals `tools/pmu`, whose tree at `c057da13` is
`13a4e16c282ae41e1ad13c4143475414cb94f521`. Its `openspec/specs/pmu`
equals Tessera's. The map of old and new commits that `filter-repo`
writes lets each earlier commit be compared the same way.

The commits of the import do not build alone: they inherit from a
workspace they no longer have. The first commit after them makes the
manifest stand alone, and from it on every commit builds.

Refused:

- `git subtree split` follows one prefix and would lose the commits
  under `tools/tessera-pmu` and `crates/pmu`.
- A fresh start with a link to Tessera's history keeps nothing for
  `git blame`, and the reasons of the Linux backend and of the limits
  of macOS are in those commits.
- Copying the specs without their history: the change that made them
  holds the proposal and the design that the crate's commits cite.

### The new repository

```
Cargo.toml  Cargo.lock  rust-toolchain.toml  clippy.toml
LICENSE  README.md  CHANGELOG.md  CONTRIBUTING.md  AGENTS.md
src/  tests/  examples/
openspec/config.yaml  openspec/roadmap.md
openspec/specs/pmu/  spec.md  design.md  contract.md  public-api.txt
.github/workflows/ci.yml  .github/workflows/release.yml
.github/scripts/check-specs.sh  .github/scripts/check-contracts.sh
```

The manifest copies what it inherited: the edition, the least Rust
version, the lints and the versions of the dependencies. An `include`
list keeps the package to the crate's own files, so that the published
crate carries no `openspec/` and no workflow. `Cargo.lock` is kept, so
that CI's `--locked` builds hold. `CONTRIBUTING.md` holds the rules of
work of this repository, short: the checks before a push, specs and
contracts as in Tessera, commits, versions and releases. `AGENTS.md`
points to it, as Tessera's does.

The crate's documentation stays complete by itself, as its spec asks.
A commit after the import rewrites the spec's links from
`../../../tools/pmu/src/` to `../../../src/` and each "Verified by" to
the paths of the tests. The commands of the workflow that the spec and
the contract name stay as they are.

### The checks of the specs

Was: Tessera's `check-specs.sh` (298 lines) and `check-contracts.sh`
(331 lines) check `openspec/` against the repository.

Will be: both are copied with the checks that are Tessera's alone
taken out: the three scripts of its own rules (`check-masks.sh`,
`check-trust.sh`, `check-greengage.sh`), and the rule for links to
`crates/` and `tools/`, which becomes one for links to `src/`, `tests/`
and `examples/`. The rest checks the same: the form of every spec and
change, the test each scenario names, the files each design names, no
closed change kept, no date or plan cited, 80 columns, the anchors of
requirements, and contracts that do not loosen against the base of a
pull request. CI pins the same version of OpenSpec as Tessera.

### CI

The ported job keeps its commands word for word, `-p pmu` too: the
contract names two of them as its checks, and the new repository's
check of contracts refuses a pull request that drops an item of a
check.

| Runner | Checks |
|---|---|
| `ubuntu-24.04` | tests in debug and release; fmt; docs; packing |
| `ubuntu-24.04-arm` | a refused user, then real counts |
| `macos-15` | no counters; Rosetta refused |
| `ubuntu-24.04` | Clippy and the API listing on five targets |
| `ubuntu-24.04` | the least Rust version and the latest stable |
| `ubuntu-24.04` | the specs; `cargo audit` weekly and on changes |

`cargo-semver-checks` joins once 0.1.0 is on crates.io: it compares
the API with the last published version and asks for the version a
change needs. The listing stays beside it: it shows any change of the
API and any difference between targets, which the contract forbids,
and `cargo-semver-checks` shows which changes break users. Actions are
pinned by commit. All runners are GitHub's standard ones, free for a
public repository.

### Releases and versions

Versions follow SemVer, as Cargo reads every version. Before 1.0 a
change that breaks users raises the second number (0.1.0 to 0.2.0) and
any other change the third. After 1.0 a break raises the first number, a
new feature the second and a fix the third. A higher least Rust version
does not break users: it raises the second number after 1.0 and the
third before it, and the changelog says so. 1.0 comes once a user
outside Tessera, such as Tarantool's batch executor, relies on the API
and the maintainer decides to hold it. The rule is for every library
crate musivum publishes; a repository of one crate tags `v0.1.0`, one of
several tags `<crate>-v0.1.0`.

`CHANGELOG.md` is kept by hand, in sections Added, Changed, Fixed,
Deprecated and Breaking, with what a user must do to move. A release
is a commit of the version and the changelog, then a signed tag.

`release.yml` runs on a tag `v*`: it checks that the tag names the
manifest's version and that CI passed on the tagged commit, then
publishes with crates.io's trusted publishing
(`rust-lang/crates-io-auth-action`, a token that lives for the job), in
a protected environment `release`. No token of crates.io is kept in the
repository. The publishing job alone has the rights `id-token: write`
and `contents: read`. The first version cannot go that way, since
trusted publishing is set on a crate that exists, so `release.yml` comes
after it: the maintainer publishes 0.1.0 by hand with a token of their
own and revokes it, then sets trusted publishing and adds the
organization's team as an owner.

### Tessera's side, in two pull requests

PR 1 removes `openspec/specs/pmu/contract.md` and changes nothing else
but the design's note that the crate's rules are kept in its own
repository. It changes only contracts and designs, so the check of
contracts lets the contract go and warns of it, and the maintainer
decides by the merge. It holds no file of this change, which would
make it more than contracts and designs. It comes after the new
repository holds the same contract, so the rules are never without a
home.

PR 2 comes after 0.1.0 is on crates.io. Its first commit is this
change's folder. Then the links of the documents to the crate point to
its repository. The last commit closes the change and does the rest
at once:

- the workspace names `pmu = "0.1"`, loses the member, and drops
  `libc` and `perf-event-open-sys`, which only the crate used;
  `Cargo.lock` follows;
- `tools/pmu` is deleted;
- the job `pmu` and the two lines of `make rust-check` leave;
- `openspec archive` retires the capability: the change declares
  `retire_capabilities`, so the archive deletes the spec, and the
  commit deletes the rest of `openspec/specs/pmu/` and the archive's
  folder;
- the list of tools in `CONTRIBUTING.md` and the roadmap follow.

These parts cannot be split. The spec names the crate's tests and the
job's commands as the proof of its scenarios, and the check of specs
fails while the spec stays and they are gone. Cargo refuses `-p pmu`
with features for a crate outside the workspace, so the job and `make
rust-check` cannot outlive the member. The commit is long, but almost
all of it is deleted lines. Tessera's three users keep their tests,
which now build against the published crate.

Refused: a git dependency on `musivum/pmu` between the two pull
requests. It would be one more switch, for no check the path
dependency does not already give.

## What we do not do

- CalVer, `YY.MINOR.PATCH`, for the crates. Cargo reads the first
  number as the one that breaks: `26.2.0` would replace `26.1.0` on
  `cargo update`, and a change that breaks users inside a year would
  break their builds, while each new year would ask them to move for
  no change. Products that no one takes through Cargo may choose
  otherwise; that is not decided here.
- Generating the changelog from commits with `git-cliff` or
  `release-plz`: the commits of this project are not written for it.
  `release-plz` may come when one repository holds several crates.
- Lowering the least Rust version below 1.98.1, which the crate
  inherits from Tessera, although its code may need no more than 1.85,
  the version its edition asks. No known user needs less; one who does
  brings the change.
- Dropping OpenSpec for the crate and keeping only its documentation:
  the maintainer kept OpenSpec, for its contract and the check that a
  rule does not loosen.

## Decisions of the maintainer

- 2026-12-20: `pmu` gets a repository of its own, `musivum/pmu`, and
  is published on crates.io.
- 2026-12-20: its history is kept.
- 2026-12-20: OpenSpec is kept in the new repository and checked in
  its CI; the crate's documentation is complete by itself.
- 2026-12-20: versions follow SemVer from 0.1.0; CalVer was weighed
  and dropped.
- 2026-12-20: the least Rust version stays 1.98.1; it no longer moves
  with Tessera's compiler.
- 2026-12-20: before 1.0 a break raises the second number and any
  other change the third; a higher least Rust version is not a break.

## Risks / Trade-offs

- [The name `pmu` is taken on crates.io before the first publishing]
  → It was free on 2026-12-20; check again before tagging. If it is
  taken, the maintainer chooses a name, and the crate's name, its
  documentation and Tessera's dependency change with it.
- [The old commits do not build] → Said in the new repository's
  README; every commit after the import builds, and CI checks it.
- [A fix lands in `tools/pmu` while the move runs] → The crate is
  frozen in Tessera from the import to PR 2; a fix goes to the new
  repository, or is carried there before PR 2.
- [Hosted runners cannot show that the counts are right on every
  processor] → As today: the two Macs by hand, and the roadmap's entry
  for x86-64 Linux on hardware, which moves with the crate.
- [The first publishing needs a token of the maintainer] → It is
  revoked once trusted publishing is set.

## Migration Plan

1. The maintainer creates `musivum/pmu`, empty and public.
2. The import is pushed as its first `main`: an empty repository has
   no branch for a pull request to aim at. From then on `main` takes
   only pull requests with CI green.
3. The stand-alone manifest, CI, the rewritten specs, the checks and
   the documents reach `main` through a pull request.
4. Tessera's PR 1 removes the contract.
5. The maintainer tags `v0.1.0` and publishes it by hand.
6. `release.yml` and `cargo-semver-checks` join the new repository;
   the maintainer sets trusted publishing and the owners.
7. Tessera's PR 2 switches to crates.io, removes the rest and closes
   the change.

Before step 7 nothing in Tessera depends on the new repository, so
each step until then is undone by deleting what it made. After step 5
a published version can only be yanked, not removed.

## Open Questions

- Which team of the organization owns the crate on crates.io: one for
  the maintainers of every published crate, or one a crate.
