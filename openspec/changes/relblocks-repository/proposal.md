## Why

The crates `relhash` (a hash table in memory its caller gives),
`relspill` (the spill of joins, groupings and sorts to files its caller
keeps) and `relkernels` (the inner loops over batches of rows kept by
columns) were made to stand alone: their contracts keep them free of
Tessera and of PostgreSQL, and CI packs and tests each alone. They
still live in Tessera's repository, and that costs their users and
their fixes:

- None is on crates.io. Another engine takes them only as a git
  dependency on Tessera's repository, 33 MiB of packed history for
  about 65 000 lines of Rust. One already does: a batch executor of
  Tarantool's SQL.
- A change of a crate alone goes through a pull request of Tessera,
  whose CI runs about 50 jobs, PostgreSQL's and Greengage's builds
  among them, for code that needs no database.
- Their version, 0.1.0, promises nothing: nothing publishes it, tags it
  or says what a new version keeps.

`pmu` and the test helpers already left the same way, to
`musivum/pmu` and `musivum/testkit`. The change takes up the roadmap's
entry `relhash-on-crates-io`. The maintainer decided on 2026-12-20 and
2026-12-21 to move all three crates at once to one repository,
`musivum/relblocks`, with their history and their OpenSpec
capabilities, under BSD-2-Clause, versioned by SemVer.

## What Changes

- A new repository, `musivum/relblocks`, holds the three crates in one
  Cargo workspace, with their history from Tessera: the commits of
  `crates/relhash`, `crates/relspill` and `crates/relkernels`, of
  `crates/tessera-spill` before it was renamed `relspill`, of their
  three capabilities, and of the five closed changes that made those
  capabilities. Older history, when the files lay in `tessera-kernels`
  and `tessera-core`, stays in Tessera.
- The new repository keeps OpenSpec: the capabilities `relhash`,
  `relspill` and `relkernels`, each with its spec, design, contract and
  listing of the public API, checked in its CI by ports of Tessera's
  `check-specs.sh`, `check-contracts.sh`, `check-trust.sh` and
  `check-masks.sh`. It has short rules of work of its own.
- Its CI runs what Tessera's runs for the crates alone: the job of each
  crate, word for word, the format, Clippy and the tests on Linux and
  macOS, the loom models, the proofs by Kani, Miri on little- and
  big-endian targets, the tests under AddressSanitizer, the fuzz
  targets, and the mutants of a pull request's lines, AVX2's among
  them. It adds the latest stable Rust beside the pinned 1.98.1, an
  audit of the dependencies and, once the crates are published,
  `cargo-semver-checks` for each.
- The crates are licensed BSD-2-Clause, as `pmu`, in place of the
  PostgreSQL license.
- Each crate is versioned by SemVer on its own, from 0.1.0, and tagged
  `<crate>-v<version>`. A break of `relhash`, whose types the other two
  name in their API, is released with a break of each of them.
  `relhash` 0.1.0 is published first, by hand, then `relspill` and
  `relkernels`; a workflow of releases publishes later versions
  through crates.io's trusted publishing.
- A change of a layout that a crate publishes and Tessera's C headers
  mirror, such as the words of a spill's state, is a break of the
  crate, as any break of its API.
- The rules of the three contracts that guard Tessera's code around a
  crate, not the crate itself, become rules of Tessera's own
  capabilities `hash-table` and `spill-format`; the new repository
  keeps the crates' halves.
- Two scenarios of `relspill`, "Values longer than a chunk" and
  "Records of another kind", describe what Tessera's nodes do, not the
  crate, and are dropped in the new repository. `spill-format` goes on
  promising that long values read back and that a block of another
  kind is refused, but no longer that each long value has a chunk of
  its own, which no test shows. The spec of `relspill` says that a
  read gives a block's kind to its caller, which checks it, as the
  code does. Three clauses on the host's work leave the crate's
  scenarios: one for `hash-table`, whose C API already promises it,
  and two for `spill-format`.
- Tessera's C modules probe, as they load, every word of a layout that
  their headers mirror from a crate, so that a release that breaks one
  as a compatible version fails the load.
- `tessera-bench` and `tessera-ab` learn to build each side of a
  comparison with a checkout of `relblocks` in place of the published
  crates, so that a change of a crate is still counted and compared on
  Tessera's benchmarks.
- **BREAKING** for Tessera's workspace only: the three crates leave
  it. Tessera takes them from crates.io and loses their capabilities,
  their jobs of CI, their fuzz targets, their mutants and their lines
  of `make rust-check` and `make rust-loom`.
- The open change `bounded-rust-calls` loses its requirement of
  `relhash`, which moves to an open change of the new repository with
  the scan it still asks of the crate. `relhash-prefetch-by-size` and
  `whole-word-decisions` stay in Tessera; their changes of a crate
  land in the new repository, the rest in Tessera.
- The roadmap's entry `relhash-on-crates-io` is done. The entries and
  findings about the crates alone move to the new repository's
  roadmap.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `relhash`, `relspill`, `relkernels`: every requirement leaves
  Tessera's specs, 55 in all. They go on in `musivum/relblocks`, the
  same promises with the paths of that repository, but for the two
  scenarios, the three clauses and the sentence above. The guideline
  of at most ten requirements a change is past by far; the maintainer
  approved the exception, since the removals are a move.
- `spill-format`: "A shared set" takes from `relspill`'s spec that a
  partition one participant takes alone is joined by it alone, as the
  crate's machine says; "A reference to a by-reference value" and "The
  writer and the reader of chunks of columns" that a refused append
  reports the host's own reason; "Reading a partition" that long
  values of a join read back. All are the host's work, which the
  crate's spec described. A new requirement, "Every layout of the
  spill's header checked at load", adds the constants and the
  alignments of `tessera/spill.h` to what the kernels' module checks.
- `hash-table`: "The C API over the crate" names "The payloads of a
  batch" for `tess_table_payloads`. A new requirement, "Every layout of
  the table's header checked at load", adds the constants of
  `tessera/table.h` that mirror a crate, the size and alignment of
  every struct that mirrors one, and the offset of every field of each
  struct C does not keep opaque, to what the kernels' module checks.

## Impact

- Code: `crates/relhash`, `crates/relspill` and `crates/relkernels`
  are deleted, their fuzz crates with them. The workspace's
  `Cargo.toml` loses the members and names the crates by their
  versions on crates.io; `Cargo.lock` and the lock of
  `crates/tessera-parquet/fuzz` follow. `tessera-kernels`,
  `tessera-capi`, `tessera-core` and `tessera-parquet` keep their
  manifests. `tools/tessera-pgtool`, `tools/tessera-bench` and
  `tools/tessera-ab` gain the build over a checkout of `relblocks`.
  `tessera-capi` gains a test of a merge that stops for a chunk or a
  larger index, which the spec of `hash-table` now names.
  `include/tessera/kernels_layout.h` gains the probes it misses.
- CI and checks: the jobs `relhash`, `relspill`, `relkernels` and
  `miri-big-endian`, the crates' lines of the jobs `kani`, `miri` and
  `loom` (`make rust-loom`), their targets in
  `fuzz.yml`, the AVX2 job of `mutants.yml`, their mutants in
  `.cargo/mutants.toml` and `.cargo/mutants-avx2.toml`,
  `check-trust.sh` and its test, the crates' exclusions in
  `check-masks.sh` and `.github/sanitizer-sites.txt`,
  `TESSERA_REQUIRE_SIMD`. `check-specs.sh` leaves links to other
  repositories alone, and gains a test; `check-entry-points.sh` names
  the three crates; the check of the crates of `tessera-parquet`
  expects `datum-arrow` alone of the workspace's.
- Specs: `openspec/specs/relhash/`, `relspill/` and `relkernels/`
  leave. The specs and designs of `hash-table`, `spill-format`,
  `aggregate`, `table-memory`, `string-bytes`, `parquet-fdw`,
  `greengage` and `regexp-functions` point to the crates in their new
  repository. `hash-table` and `spill-format` gain a contract each,
  and the clauses above.
- The SQL suites `join` and `spill_damage` keep their tests; their
  marks that name scenarios of `relspill` go, and `spill-format` goes
  on promising what those scenarios did, but a chunk of its own for
  each long value.
- Public headers: `include/tessera/spill.h`, `table.h` and `text.h`
  point to the crates in their comments; `table.h` and `spill.h` gain
  kinds of their layout probes, which `tessera-capi` reports. No
  setting and no SQL behavior changes.
- Documents: `README.md` and `docs/testing.md` (where the crates are
  tested), `CONTRIBUTING.md` (the repository's crates, and how to work
  on a crate with Tessera), `docs/kernels.md`, `docs/table.md`,
  `docs/spill.md`, `docs/nodes.md`, `docs/function.md`, the README of
  the benchmarks, the roadmap.
- Open changes: `bounded-rust-calls`, `relhash-prefetch-by-size` and
  `whole-word-decisions`.
- Outside Tessera: the repository `musivum/relblocks`, the three crates
  on crates.io and their owners, the maintainer's token for the first
  publishing; users that take the crates by git from Tessera move to
  crates.io.
