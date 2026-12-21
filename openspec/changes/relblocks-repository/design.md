## Context

Three crates of Tessera's workspace are meant for any engine:

- `relhash`, about 23 500 lines: the hash table, in blocks its caller
  gives, its Bloom filter, marks and counts, and the masks of rows;
- `relspill`, about 24 800 lines, on `relhash`: the formats a spill
  writes and the machines that decide a spill of a join, a grouping
  or a sort, with files its caller keeps;
- `relkernels`, about 17 200 lines, on `relhash`, `anyhow` and
  `memchr`: the inner loops over batches kept by columns.

Each has `publish = true`, and version 0.1.0 and the PostgreSQL license
from the workspace. `relhash` and `relspill` have fuzz crates of their
own, with their own locks. `relhash` is a public dependency of the
other two: `relkernels` exports its masks of rows, and `relspill`'s
signatures name its types. In Tessera, `tessera-kernels` uses all
three (`relhash` with its feature `alloc`), `tessera-capi` uses
`relspill`, and `tessera-core` and `tessera-parquet` use `relkernels`.

Their capabilities hold 30, 22 and 3 requirements, 190 scenarios in
all, with a design, a contract and a listing of the public API each.
CI checks them in a job for each crate, which packs the crate and
tests it as the only package, and in the shared jobs of Kani, Miri,
loom, AddressSanitizer, fuzzing and mutants. Two scripts check rules
of their contracts: `check-trust.sh` (every read of a table's blocks
and of a spill's bytes is a trust point of the design) and
`check-masks.sh` (no crate but `relhash` defines a mask of rows).

The crate `pmu` and the test helpers `alloc-count` and `edgecases`
left Tessera the same way, to `musivum/pmu` and `musivum/testkit`;
this change repeats `pmu`'s steps where they fit. The crates already
take the test helpers from `musivum/testkit` as git dependencies of
their tests.

Tessera's `check-contracts.sh` compares the contracts of a pull
request with those of its base: a contract that is gone, or a rule
whose words change, fails the check, unless the pull request changes
nothing but contracts and designs. A rule's "Checked by" keeps every
item it names.

## Goals / Non-Goals

**Goals:**

- `musivum/relblocks` builds, tests, checks its specs and publishes
  the crates by itself, with no file of Tessera.
- `git log` and `git blame` there show each crate's history from the
  day it became a crate.
- What the crates promise does not change: the same requirements, the
  same public API, the same code, but for what describes Tessera's
  nodes, not a crate: two scenarios and the clauses on the host's work
  that the audit below finds stay with Tessera, and one sentence of
  `relspill`'s spec says what its reader checks.
- Tessera builds and passes its checks at every step, keeps every
  check of its own code, and its benchmarks still compare a change of
  a crate.

**Non-Goals:**

- No change of the crates' code or API, but tests: a mutant of
  `relkernels` that only Tessera's tests catch today gets a test of the
  crate. A fix found on the way is a pull request of the new
  repository, after the move.
- No new name for what the crates name after Tessera, such as the
  variable `TESSERA_REQUIRE_SIMD` that a test of `relkernels` reads:
  that is code, for a later version.
- No error type of `relkernels` in place of `anyhow`: the roadmap's
  entry for Tarantool holds it, and in 0.x it is a version 0.2.
- No shared action or workflow for the checks of specs across the
  repositories of musivum.

## Decisions

### The whole

```
 musivum/tessera                         musivum/relblocks
 ───────────────                         ─────────────────
 crates/rel*, specs/rel*, the
 five changes that made them ── filter-repo ─▶ main: the history
 jobs, scripts, mutants ────── ported ─────▶ PR: a workspace of its
                                               own, CI, specs, checks
                                             PR: two rules narrowed
 PR A: three contracts out,
       Tessera's halves into
       hash-table, spill-format
                                             PR: the change of a
                                               relhash scan
                                             cargo publish by hand:
                                               relhash, then the two;
                                               tags
 PR B: crates from crates.io ◀────────────── 0.1.0 of each
       probes, benchmarks,                   PR: release.yml,
       the rest removed,                       semver-checks
       the change closed
```

The new repository comes first and holds everything before Tessera
lets anything go. Tessera then moves its contracts' rules, as its check
of contracts asks, and, once the crates are on crates.io, switches to
them and removes the rest.

### History

Was: the crates' commits are among Tessera's 2 300. `relhash` became a
crate on 2026-10-12, `relspill` was `crates/tessera-spill` until it
was renamed, and `relkernels` became a crate on 2026-12-15. Before,
much of their code lay in `tessera-kernels` and `tessera-core`, beside
code that stays in Tessera.

Will be: `git filter-repo` over a fresh clone of Tessera keeps the
paths of the crates, the old path of `relspill`, the three
capabilities and the five closed changes that made them, and renames
the old path to the new:

```sh
git clone --single-branch --branch main --no-tags \
  https://github.com/musivum/tessera.git relblocks
cd relblocks
git filter-repo --preserve-commit-hashes \
  --path crates/relhash/ --path crates/relspill/ \
  --path crates/tessera-spill/ --path crates/relkernels/ \
  --path openspec/specs/relhash/ --path openspec/specs/relspill/ \
  --path openspec/specs/relkernels/ \
  --path openspec/changes/table-crate/ \
  --path openspec/changes/relhash-spec-table/ \
  --path openspec/changes/relhash-spec-partitions/ \
  --path openspec/changes/spill-crate/ \
  --path openspec/changes/kernels-crate/ \
  --path-rename crates/tessera-spill/:crates/relspill/
```

A dry run over Tessera's `main` at `5553e4e4` kept 304 commits, all
the maintainer's. The last tree of each crate and of each capability
equals Tessera's at that commit. The paths stay those of Tessera, so
that a mutant named by its file and line, and a link of a spec, means
the same in both repositories. `--preserve-commit-hashes` keeps the
hashes the messages cite, which are Tessera's; the README says so.

Following each file back into `tessera-kernels` and `tessera-core` was
refused: the commits before a crate existed would hold half a crate
that never built, and pruning them file by file has no check like the
equality of trees. That history stays in Tessera, and each crate's
design names the commit that made it.

The import is 304 commits, more than GitHub merges by rebase in one
pull request, so it is pushed as the first `main` of an empty
repository, as `pmu`'s was. The commits of the import do not build
alone: they inherit from a workspace they no longer have. From the
first commit after them, every commit builds.

### The repository

```
Cargo.toml  Cargo.lock  rust-toolchain.toml  clippy.toml  Makefile
LICENSE  README.md  CONTRIBUTING.md  AGENTS.md
.cargo/mutants.toml  .cargo/mutants-avx2.toml
crates/relhash/     Cargo.toml README.md CHANGELOG.md LICENSE src fuzz
crates/relspill/    Cargo.toml README.md CHANGELOG.md LICENSE src tests fuzz
crates/relkernels/  Cargo.toml README.md CHANGELOG.md LICENSE src tests
openspec/config.yaml  openspec/roadmap.md
openspec/specs/{relhash,relspill,relkernels}/
  spec.md design.md contract.md public-api.txt
.github/workflows/  ci.yml fuzz.yml mutants.yml nightly.yml
.github/scripts/    check-specs.sh check-contracts.sh check-trust.sh
                    check-masks.sh and their tests
```

- The workspace copies from Tessera's what the crates inherit: the
  edition 2024, the least Rust version 1.98.1 that
  `rust-toolchain.toml` pins, the lints with `clippy.toml`, the
  allowed `cfg`s (`loom`, `kani`, `count_allocations`), the versions
  of `anyhow`, `memchr`, `proptest` and `loom`, the profile of the
  mutants, and the git dependencies on `musivum/testkit`.
- Each crate has a version of its own in its manifest, not the
  workspace's. `relspill` and `relkernels` name `relhash` as
  `{ path = "../relhash", version = "0.1.0",
  default-features = false }`, so that the packed crate names the
  published one, and the lowest version it names is one whose API it
  uses.
- `license = "BSD-2-Clause"`, as `pmu`: license checkers of Rust's
  world list it by default, and the PostgreSQL license often not.
  Every commit of the crates is the maintainer's, who chose it. The
  text is in `LICENSE` at the root and in each crate's folder, so that
  each package carries it.
- `repository` names `musivum/relblocks`; the README of each crate,
  its page on crates.io, links to its design and to `relhash` in the
  new repository. `CHANGELOG.md` is kept for each crate by hand.
- `Makefile` keeps the targets of Tessera's that test the crates,
  `rust-check` and `rust-loom`, over the crates alone. The line of
  `make rust-check` that the contract of `relhash` names stays word
  for word.
- The mutants' configurations keep the crates' entries, the crates
  alone among their packages of tests; `cargo mutants --list` of each
  crate gives the same mutants in both repositories before the
  exclusions the move adds, and after them differs by those alone.
  Tessera judges a mutant of a crate by the tests of
  `tessera-core`, `tessera-kernels` and `tessera-capi` too. While the
  crates are frozen, every mutant of each crate, AVX2's among them, runs against
  the crate's own tests alone; each one they miss gets a test of the
  crate, or an exclusion with its reason and an entry of `relblocks`'s
  roadmap.
- The fuzz crates stay workspaces of their own with their locks, in
  their places.

### The specs

The three capabilities move as they are, with three kinds of edits in
the new repository:

- The links of the specs and designs to Tessera's other capabilities
  become links to Tessera's repository; the files of Tessera leave
  each design's `## Files`; the designs of `relspill` and `relkernels`
  lose their refusal to publish, and the spec of `relspill` its words
  on Tessera's workspace.
- Thirty-three scenarios name a test of Tessera, 24 of `relhash` and 9
  of `relspill`: the C API's tests of tables, spills, groupings and
  runs in `crates/tessera-capi/tests/`, and the SQL suites `table`,
  `join` and `spill_damage`. Thirty-one keep a test of the crate
  beside it, and the item of Tessera leaves their "Verified by".
  Tessera's tests stay and run as before.
- Each of the 31 was read against its crate tests, clause by clause,
  since a test of Tessera may show a clause no test of the crate
  does. Twenty-seven are shown whole by the crate's tests. In one a
  clause is on the crate's code and gets a test of the crate: rows of
  70 words in "Rows of more than 64 words appended by partition". In
  three a clause is on what the host does, and leaves the crate's
  scenario:
  - "also through the C entry point" of `relhash`'s "Pointers to the
    payload of one record": `hash-table`'s "The C API over the crate"
    promises that `tess_table_payloads` does what the crate's "The
    payloads of a batch" says, as it does for each call it lists, and
    the test of the C API still runs it under Miri. The requirement
    named "Looking rows up" for that call, and now names the one that
    holds the promise;
  - "in pieces if it does not fit" of `relspill`'s "A partition taken
    alone": the crate's machine decides to split the partition or to
    read it in pieces, and the host does what it says;
    `spill-format`'s "A shared set" promises that the participant
    joins it alone, as the machine's actions say, with a scenario of
    its own;
  - "the host reports its own reason" of `relspill`'s "A source of the
    host that cannot give", for a chunk and for a value:
    `spill-format`'s scenario "An expanded value refused by the append
    of columns" takes it for a value, and a scenario of "The writer
    and the reader of chunks of columns" for a chunk.
- Two scenarios of `relspill` have no test of the crate: "Values
  longer than a chunk" and "Records of another kind". Each describes
  what Tessera's nodes do. The join chooses a chunk of its own for a
  long value of its inner side (`nodes/hashjoin_spill.c`), while those
  of its outer side share a buffer that grows: that is the node's
  choice,
  which `spill-format`'s design says; its spec promises that such
  values read back, alone in "Reading a partition", with a scenario of
  its own that the suite's test of long values shows, and among
  participants in "Bounds agreed by the participants". The host refuses a
  block of the wrong kind (`runtime/spill.c`), since the crate's
  reader gives the kind in a block's header and takes no kind to
  expect; `spill-format` promises it in "Damage under a node". The two
  scenarios leave `relspill`'s spec in the new repository, and the
  sentence of "Any bytes, a bounded read" that has a read give only
  the kind the caller expects says what the crate does: a read gives
  a block's kind, and the checks of a chunk of columns are calls of
  their own that the caller makes.

### The checks of specs

`check-specs.sh` and `check-contracts.sh` are copied as `pmu` ported
them, with the rule for links aimed at `crates/`, and
`check-trust.sh`, `check-masks.sh` and the test of `check-trust.sh`
as they are. `pmu`'s port calls neither script, so `check-specs.sh`
calls both, and a case of a mask planted in `relspill` shows that
`check-masks.sh` fails. The steps of CI that a contract names keep
their commands word for word, `-p relhash` and the others, the names
of the matrix of Kani among them, since the check of contracts refuses
a pull request that drops an item of a check.

In Tessera, `check-specs.sh` looks for every link to a requirement,
`spec.md#requirement-`, in the local specs, also inside a link to
another repository. It learns to leave a link that starts with
`https://` alone, with a test of both cases, before Tessera's links
to the crates' requirements point to `relblocks`. Such a link names a
tag or a commit, not `main`, and the script resolves it against a
checkout of `relblocks` at that revision when one is named.

### The contracts

Some rules guard code of Tessera, not of a crate: their checks read
`nodes/`, `runtime/` or the C API. A rule's invariant has one owner,
the repository whose code can break it:

- "References checked by the crate" of `relhash` binds every caller:
  code outside the crate reaches a table's bytes only through its
  calls, but for the reads and writes of a chunk and the tests of
  damage it allows. It stays in `relblocks` as it is, where `relspill`
  is such a caller, and Tessera's `hash-table` gains the same rule over
  Tessera's code, its exceptions and its review word for word.
- "The masks of rows are the crate's" of `relhash` has two halves. In
  `relblocks` it narrows to its crates: no other one defines a mask.
  Tessera's `hash-table` takes the rest: no crate of Tessera defines
  one, but the conversion of `tessera-capi` that `check-masks.sh`
  allows, and the C API describes the crate's layout, turned into the
  crate's type at its edge; checked by Tessera's `check-masks.sh` and
  by the layout probes.
- "One owner for each rule of a spill" of `relspill` has two halves.
  Tessera's `spill-format` takes the rule over its nodes, planners and
  runtime whole, with its review. In `relblocks` it narrows to the
  crate: its machines take each of these decisions and leave none to
  their caller, checked by a review of every event and action a change
  adds.
- "No cost to Tessera" of each crate stays in `relblocks`: only a
  change of a crate can break it there. Each keeps its words and what
  its review asks, the hint's bound and runs of `relhash`, the C
  modules of `relspill`, the counters of `relkernels`; its review runs
  `tessera-bench` over two checkouts of `relblocks`, the change's base
  and the change, at one revision of Tessera (below). A change of
  Tessera that takes a new version of a crate is measured as any
  change of a hot path is.

The forecasts split the same way: an entry that names a part of
Tessera, such as the nodes, the C API or `runtime/spill.c`, goes with
that part's half to the contract of `hash-table` or `spill-format`,
and the crate's half stays. An entry of `relkernels`, which no
contract of Tessera answers for, stays whole and names Tessera's parts
as those of another repository.
Both repositories change rules only by pull requests of contracts and
designs alone, which their checks of contracts warn of and the
maintainer decides by the merge.

### CI

| What | Where |
|---|---|
| the job of each crate alone | moves, word for word |
| Miri, big-endian (`relspill`) | moves |
| mutants of AVX2 (`relkernels`) | moves |
| format, Clippy, tests (Linux, macOS) | split |
| loom, Kani, Miri | split |
| ASan, the tests of a workspace | both, each its own |
| fuzz targets, nightly fuzzing | split |
| mutants of a pull request's lines | split |
| PostgreSQL, Greengage, Miri of the C API | stay |

A split job runs the crates' share in `relblocks` and the rest in
Tessera: `make rust-loom` keeps `tessera-parquet`'s models, `kani` its
five other crates, `miri` the reader of Parquet files, `fuzz.yml` the
targets of `tessera-parquet` and `pg-regex`. Kani's step keeps its
`pipefail`, its limits for a harness and its check of covers. The jobs
of `relblocks` that test the vector code set `TESSERA_REQUIRE_SIMD`;
Tessera's lose it, since only `relkernels`'s test reads it.

The jobs of `relblocks` run on every pull request, but the fuzzing,
Kani and the mutants, which run on the files they test: there is no
filter of documents as in Tessera, so CI's result on a commit of
`main` always holds the tests. The ruleset of `main` requires the jobs
that run on every pull request; a filtered one would keep a pull
request of documents waiting forever.

The new repository adds the latest stable Rust beside the pinned
1.98.1, `cargo audit` weekly and on changes of the dependencies, and,
once the crates are on crates.io, `cargo-semver-checks` for each, with
default features, all features and none. Actions are pinned by
commit. The runners are GitHub's standard ones, free for a public
repository.

Two of Tessera's checks see the crates only while they are in its
tree:

- `check-entry-points.sh` checks the objects of the workspace's crates
  in the libraries for C names; it names the three crates beside them,
  so that an object of theirs is still checked. Its search for a
  volatile read covers Tessera's sources alone.
- `sanitizer-sites.sh` lists the sites of Tessera's sources that the
  suites under the sanitizers must reach. Seven slices made from a
  pointer in `relhash` that the suites reach today leave the list.
  The suites still run the crates under the sanitizers, and `relblocks`
  runs every test of `relhash` under Miri and ASan, which check each
  such slice the tests make.

### Versions and releases

Each crate is versioned by SemVer on its own, as every library crate
musivum publishes: before 1.0 a break raises the second number and
any other change the third; a higher least Rust version is not a
break. A repository of several crates tags `<crate>-v<version>`, such
as `relhash-v0.1.0`.

`relhash`'s types are in the API of the other two, and a type of one
version of `relhash` is not that of another, so a break of `relhash`
is a break of both: they are released with it, each with its second
number raised. A crate that uses a new item of `relhash` raises the
lowest version of `relhash` it names. CI packs the three together, so
that a crate builds against the `relhash` of the same commit when
that version is not yet published. `release.yml` publishes `relhash`
first; before it publishes another crate, it builds that one packed
against the lowest `relhash` its manifest accepts, from crates.io
alone, and stops while that version is not there. CI runs the same
build on every pull request whose lowest `relhash` is on crates.io,
so that a crate that uses a new item without raising its bound fails
before a tag.

A change of a layout that a crate's documentation publishes and that
a C header of Tessera mirrors is a break, as a change of the API is:
the words of a spill's state, the size of a record, the offsets of a
block. `cargo-semver-checks` does not see the value of a constant, so
the crate's `CHANGELOG.md` and its review say it.

The first version of each crate is published by hand by the
maintainer, since trusted publishing is set on a crate that exists.
Before anything is published, a fuzzing of an hour a target runs on
the commit to publish, each name is checked free and the three are
packed together by a dry run. Then `relhash` is published, and the
other two once crates.io lists it, each packed again against it. The
tags follow on the published commit, so that a taken name leaves no
public tag behind, and the token is revoked. A package holds its
folder's files but the fuzz crate, which Cargo leaves out, with the
manifest Cargo rewrites and the files it adds; the commit it was made
from is in its `.cargo_vcs_info.json`.

`release.yml` publishes a later version on a tag `<crate>-v*`. It
takes the crate from the tag and refuses one not among the three,
reads that crate's version with `cargo metadata`, refuses a tag that
names another version, a commit off `main`, a commit on which CI did
not pass, and, for `relhash` and `relspill`, whose targets they are,
one without a passed run of `fuzz.yml` by hand, the hour a target that
goes before each release, as the run's title says: `fuzz.yml` names a
run by its seconds a target, and fails when it runs fewer targets than
the crate has. Then it runs `cargo publish --locked -p <crate>` with
crates.io's trusted publishing, in a protected environment
`release`.
The job that publishes alone has `id-token: write`. A ruleset lets
only the maintainers create, move or delete a tag `*-v*`, as for
`pmu`.

### The C boundary

Tessera names `relspill = "0.1"` and keeps `Cargo.lock`; every build of
the workspace in CI passes `--locked`. An exact version, `=0.1.x`, was
weighed: it would make each compatible release a change of Tessera's
manifest, and it does not check a layout. What checks it is the C
modules' probes: when they load, they compare the sizes and offsets of
their headers with the library's (`kernels_layout.h`), and a mismatch
fails the load. The probes miss some of what the headers mirror:
constants such as the counters of a shared build,
`TESS_BUILD_COUNTER_WORDS` of `relspill`, or `TESS_TABLE_MAX_CHUNKS`
of `relhash`, which the library does not report, the alignment of
every type, and the fields of some structs, such as
`TessSpillEntry`, whose size alone is probed, so that two fields swapped
pass. PR B lists every constant and struct of `spill.h` and `table.h`
that mirrors a crate, and gives each one the probes miss a kind of
`tess_table_layout` or of the spill's probe, reported by `tessera-capi`,
with the size, the alignment and the offset of every field of every
type, but for a struct C keeps opaque, such as `TessBuildParticipant`,
and the buffers of a machine's state, compared by size and alignment
alone: a release of a crate that breaks a layout
as a compatible version then fails Tessera's load, not a query. The new
kinds are additions to the C API, and a requirement of `hash-table`
and one of `spill-format` promise them, "Every layout of the table's
header checked at load" and its twin for the spill's header, beside
the layouts that "The C API over the crate" of each already names.

### Working on a crate with Tessera

A change of a crate alone is a pull request of `relblocks`, released
when a user needs it. A change that needs both, such as a kernel and
its caller in Tessera, is made so:

1. A branch of `relblocks` holds the crate's half.
2. A branch of Tessera builds over it by a `[patch.crates-io]` of the
   crates in its `Cargo.toml` and in that of the fuzz workspace of
   `tessera-parquet`, with their locks updated for the crates each
   uses, and `cargo metadata` showing where each comes from:
   a path on the machine, and the commit of `relblocks` by git for
   Tessera's CI, so that its suites, its sanitizers and its random
   queries run over the crate's half before it is released. For a
   break, the branch names the new version in its manifests first,
   since a patch of a version the manifest does not accept goes
   unused. The patch is never merged.
3. The crate's half is reviewed, merged and released; for a
   compatible change, a version of the third number.
4. Tessera's branch drops the patch and takes the release, by `cargo
   update -p <crate>` in each workspace that uses the crate, with
   `cargo metadata --locked` showing it from crates.io at that
   version, and is merged against it.

Tessera's `main` never names a branch, a path or a git revision of
`relblocks`. The cost is two pull requests and a release for each such
change, which the maintainer accepted. `CONTRIBUTING.md` of both
repositories says how.

`tessera-bench` compares two sides built from two snapshots, and
refuses sides whose manifests or locks differ, since their counts
would not compare. A local patch is in only one side's manifest, so
the tool refuses it. Each side may therefore name a checkout of
`relblocks`, `--base-relblocks DIR` and `--candidate-relblocks DIR`,
both or neither:

- after the snapshot of a side is taken, or duplicated when both sides
  are one revision of Tessera, and before its files are hashed, the
  tool copies the checkout's tracked files under
  `relblocks/` and adds the same `[patch.crates-io]` of the three
  crates to its manifest, so that the two manifests stay equal;
- Cargo then updates the snapshot's lock for the three crates alone,
  and the sides' locks are compared as today, so that a change of a
  crate's dependencies refuses the comparison;
- the files of each checkout that shape a build are compared as the
  side's own, and each checkout's revision is written beside the
  run's;
- before it builds, the tool asks `cargo metadata` where each of the
  three crates comes from on each side, and fails unless it is that
  side's checkout: Cargo only
  warns of a patch it does not use, as for a checkout whose version
  Tessera's manifest does not accept, and a configuration of Cargo in
  a parent folder could patch both sides alike.

A measured change raises no version: the two checkouts carry one
version of each crate, so that the sides' locks agree, and the release
that raises it is a commit of its own after the measured ones. Two
checkouts of different versions are refused, as any other difference
of the locks.

The checkout is taken by `tessera-pgtool`'s snapshot, which both
`tessera-bench` and `tessera-ab` build from, so each tool gives the two
options, for its programs, its counts, its machine code and its
modules. `--disasm` across a crate's move between versions, whose
manifests differ, takes `--same-crate` as today. The README of the
benchmarks and `docs/measuring.md` name the new options. From the
import to PR B, `relblocks` merges no change of a crate's code but
those carried from Tessera, which Tessera's checks have measured.

### The open changes

Each of the three open changes keeps its folder in Tessera, and PR B
rewrites its tasks for two repositories: which pull request is
`relblocks`'s, which release Tessera's half waits for, and the two
checkouts and the fixed Tessera revision that a measurement names.

- `bounded-rust-calls`: its requirement of `relhash`, "The passes over
  a whole table in pieces", is in its delta only; the code of its
  passes is on `main`, the scan that stops at the end of a chunk (its
  task 5.3) is not. The requirement, the scan with its proof, what its
  close was to write into `relhash`'s design and the roadmap's entry
  for a crossed boundary of `relhash` move to an open change of
  `relblocks`, `relhash-scan-pieces`, whose scenario of the scan stays
  pending. Tessera's change keeps the sort in pieces and its C part:
  the model of a scan that the sort's proof (its 5.4) runs over stays
  beside that proof, and the sort waits for a release of `relhash`
  with the scan. How that proof and the scan's proof keep one model,
  from the published crate under `cfg(kani)` or as a copy checked
  against it, is decided in that change's design before its 5.4. Its
  counts of the sort (its 5.6) compare with a base counted again over
  the published crates. Its delta of `hash-table` links to the
  requirement in the open change of `relblocks` at a commit, and a
  task of its own aims it at `relhash`'s spec at a tag once a release
  holds it. The scenario of `bounded-rust-calls` that joins the passes
  made and the scan to come is split in three in `relblocks`: the
  pieces against their model, which the tests show, and two that stay
  pending, each pass in one call against its pieces and the scan.
- `relhash-prefetch-by-size` and `whole-word-decisions` have no delta
  of the crates. They stay in Tessera, where their measurements run,
  and their changes land where the code they change lies.
  A measurement holds fixed the side it does not change: two checkouts
  of `relblocks` over one revision of Tessera for a change of a crate,
  two revisions of Tessera over one checkout for a change of Tessera's
  code, such as the columns of `tessera-capi` that
  `whole-word-decisions` changes. A task that changes a crate is a
  pull request of `relblocks`, as above. The words that
  `relhash-prefetch-by-size` plans for the hint in "No cost to
  Tessera" are in `relblocks`'s contract after the move; a change of
  them is a pull request of contracts and designs alone there.

### Tessera's side

PR A changes contracts and designs alone: it deletes the three
contracts, adds the contracts of `hash-table` and `spill-format`, and
says in the designs of the three crates where their rules are kept. It
is made from `main` and holds no file of this change, which would make
it more than contracts and designs. It comes after `relblocks` holds
the contracts, so the rules are never without a home.

PR B comes after the three crates are on crates.io. It is opened
with its steps but the close, and with the outcome that the close's
checks give on the machine; the maintainer approves the outcome, and
the close is pushed after it:

1. this change's folder;
2. a test of `tessera-capi` for "A merge stops for a chunk or a larger
   index" of `hash-table`, whose spec names a test of `relhash` today;
3. `check-specs.sh` leaves a link to another repository alone but
   resolves one to `relblocks` against a named checkout, and a test of
   the script shows a link that resolves, one that does not, and a
   broken local one;
4. the links of Tessera's specs, designs, documents, headers and open
   changes to the crates point to the new repository, at the tags of
   0.1.0; no `## Files` names a file of a crate;
5. the probes of the layouts that the headers mirror and miss today;
6. `--base-relblocks` and `--candidate-relblocks` in the snapshot of
   `tessera-pgtool`, given by `tessera-bench` and `tessera-ab`, with
   tests over a workspace that takes a crate as from a registry;
7. the open changes' tasks for two repositories;
8. the close, in one commit: the workspace takes the crates from
   crates.io, loses the members and the dependencies only they used,
   with `Cargo.lock` and the fuzz lock of `tessera-parquet`; the three
   folders deleted; the jobs, lines and scripts of CI above, with the
   check of the crates of `tessera-parquet`, which no longer finds
   `relkernels` among the workspace's; the marks of `join.sql` and
   `spill_damage.sql`; `bounded-rust-calls` without its delta of
   `relhash`; `openspec archive`, which retires the three
   capabilities, then their folders and the archive's deleted;
   `CONTRIBUTING.md`; the roadmap.

The close cannot be split: the specs name the crates' tests and jobs
as their proofs, so the check of specs fails while the specs stay and
those go, and Cargo refuses `-p relhash` for a crate outside the
workspace. Almost all of its lines are deleted ones. Before it is
pushed, the machine code over the published crates is compared with
that of the commit before it, which has the new probes: every
benchmark program, `sort`, `table_passes` and `count_filters` by name,
and the modules `nodes` and `kernels`; the lock's difference is the
three crates alone; and the new options run.

### The roadmap

- Done: `relhash-on-crates-io`.
- Move to `relblocks`: `relkernels-for-tarantool`,
  `relhash-counts-boundary`, and the findings of "Not placed" about a
  crate alone.
- Stay in Tessera, their capabilities renamed to Tessera's own:
  `spill-runs-host`, `spill-file-set-owner`, `spill-block-kinds`,
  `phase-injection-points`, and the entries of aggregates that name
  `relhash` beside `aggregate`. Each concerns Tessera's code around a
  crate.
- `relhash-prefetch-by-size` stays, with its change.
- A step of a release left undone, such as the trusted publishing, is
  an entry of `relblocks`'s roadmap.

### The freeze

The crates are frozen in Tessera from the import to PR B. A commit of
Tessera that touches a crate in between, from an open change or a fix,
goes to `relblocks` by a pull request there before the first
publishing. Before the close, the files of each crate in Tessera are
compared with those of its folder at its tag: they differ only by
what `relblocks` added, its manifest, README, license and changelog,
and by the tests that the mutants and the audit of the scenarios
asked for, each listed in the outcome; no line outside the tests
differs.

## What we do not do

- One repository a crate: `relspill` and `relkernels` build on
  `relhash` and name its types, and a change of its API reaches them
  in one pull request.
- A git dependency of Tessera on `relblocks` between the steps: one
  more switch, for no check the path dependency does not give.
- Keeping `relkernels` in Tessera because it changes with Tessera's
  speed work: so do the other two, and Tarantool's executor needs all
  three from crates.io.
- An exact version of `relspill` in Tessera (above).
- Lowering the least Rust version below 1.98.1: no known user needs
  it; one who does brings the change.
- Generating the changelogs with `release-plz` or `git-cliff`, which
  the commits of this project are not written for. It may come once
  releases are frequent.

## Decisions of the maintainer

- 2026-12-20: the three crates move to one repository with a Cargo
  workspace, named `musivum/relblocks`, and are published on
  crates.io; versions follow SemVer from 0.1.0, tagged
  `<crate>-v<version>`.
- 2026-12-21: all three move at once; a change for both
  repositories goes through a local patch and a release.
- 2026-12-21: the test helpers live in `musivum/testkit`, taken as git
  dependencies of the tests.
- 2026-12-21: the license is BSD-2-Clause.
- 2026-12-21: `SetValue::WORD_KEYS` of `relkernels` was hidden from
  the documented API before the first version, so that removing it is
  no break.
- 2026-12-21: the change is approved, with its exception to the
  guideline of ten requirements a change: it removes 55, which go on
  in `relblocks`, modifies five and adds two.
- 2026-12-21: `relspill`'s sentence that a read gives only the kind
  and the shape the caller expects is rewritten to the code: the
  reader gives a block's kind in its header, and the caller checks it
  and calls the checks of a chunk of columns. The reader's API stays.
- 2026-12-21: the promise that each long value goes to disk in a
  chunk of its own leaves the specs; it stays a decision of
  `spill-format`'s design, for the join's inner side.

## Risks / Trade-offs

- [A name is taken on crates.io before the first publishing] → All
  three were free on 2026-12-20; checked again before publishing. If
  one is taken, the maintainer chooses a name, and the crate, its
  documentation and Tessera's manifest change with it.
- [The old commits do not build] → Said in the README; every commit
  after the import builds, and CI checks it.
- [A change of a crate lands in Tessera during the freeze] → Carried to
  `relblocks` before the first publishing, and compared before the
  close (above).
- [Two pull requests and a release for a change of both repositories]
  → Accepted by the maintainer; a compatible release is one tag, and
  `release.yml` publishes it.
- [A crate on crates.io builds other machine code than from a path] →
  The same sources and profile build the same code; PR B compares the
  machine code before the close.
- [A release breaks a mirrored layout as a compatible version] →
  Tessera's lock takes it only by a pull request, and the probes fail
  its load (above).
- [Fewer of Tessera's checks see the crates] → The sanitizers' reach
  of seven sites of `relhash` and the search for a volatile read in
  the crates leave Tessera; `relblocks` checks the same code by Miri,
  ASan, Kani and its contracts. Tessera's suites, sanitizers and
  random queries see a change of a crate before its release only
  through a branch over a git patch, which the work over two
  repositories asks for (above).
- [The first publishing needs a token of the maintainer] → It is
  revoked after the three are published.

## Migration Plan

1. The maintainer approves this change.
2. `musivum/relblocks` is created, empty and public, merges by rebase
   only; the import is pushed as its first `main`.
3. A pull request of `relblocks` makes it a workspace of its own,
   with CI, specs and checks; then the ruleset of its `main`.
4. A pull request of `relblocks` of contracts and designs alone
   narrows two rules to the crates.
5. Tessera's PR A moves Tessera's halves into its own contracts.
6. A pull request of `relblocks` opens `relhash-scan-pieces`.
7. The maintainer publishes the three crates by hand, then tags them.
8. A pull request of `relblocks` adds `release.yml` and the checks of
   versions; the maintainer sets trusted publishing.
9. Tessera's PR B, after step 7, switches to crates.io and closes the
   change.

Before step 9 nothing in Tessera depends on the new repository, and
each step is undone by deleting what it made. After step 7 a published
version can only be yanked.

## Open Questions

None. The maintainer answered the three with the approval of the
proposal, as "Decisions of the maintainer" says.
