# Proposal

## Why

The crate `relspill` decides how a table spills to disk: whether it
splits into partitions, which partition goes to disk, and who joins one
that went. Its machines take these decisions, and a node of Tessera
reports events to a machine and does what it answers.

The C API of Tessera still offers six steps of these decisions one by
one, from the time before the machines, when a node wrote the loop
itself. No node calls them now: only tests do. They are a second way to
decide, and a wrong one beside a machine: a partition that
`tess_table_spill_evict` marks looks to the machine of a join like one
it sent already.

`relspill` closes the functions behind these calls in its next version,
0.2.0. Tessera cannot build over that version while it offers them.

## What Changes

- **BREAKING** Six calls leave `tessera/table.h` and the table of
  operations of `tessera/kernel_ops.h`: `tess_build_step`,
  `tess_table_spill_split`, `tess_table_spill_evict`,
  `tess_table_spill_splits`, `tess_table_spill_start` and
  `tess_table_spill_take_alone`. So does the type `TessSpillWeights`,
  which only one of them takes.
- `TESS_KERNEL_OPS_ABI_VERSION` stays 0, though the table of operations
  loses fields in its middle: `docs/bridge.md` keeps every version at 0
  until the first public release.
- What the comments of these calls say of the two rules, which partition
  goes to disk and when one splits, moves to `tessera/spill.h`, where a
  node sets the weights of the machines.
- The tests that used the calls play the other participant by a second
  machine, as another process does.

Nothing changes in SQL: not a plan, a result, a setting, a line of
`EXPLAIN` or an error.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hash-table`: "The C API over the spill of the crate" names the calls
  that stay, and promises that no call decides beside the machines.

## Impact

- Public headers: `tessera/table.h`, `tessera/spill.h` (comments),
  `tessera/kernel_ops_list.h`, `tessera/kernels_layout.h`.
- Rust: `crates/tessera-capi/src/c/shared_spill.rs`, `table.rs` and
  `mod.rs` there, and the tests of that crate. The crates stay at
  `relspill` 0.1.0: this change goes before that version's release, and
  taking 0.2.0 is a pull request of its own after it.
- C: no code of a node, a comment of `nodes/hashjoin_spill.c`; the test
  module `test/tessera_table_test.c`, which the suite `table` runs. The
  expected file of the suite `kernels` counts the numbers of the layout
  checks, and eight of them go.
- Settings: none.
- Documents: the design of `hash-table`, `docs/bridge.md`,
  `docs/spill.md`, `docs/nodes.md`, `.github/entry-points.txt`,
  `.github/sanitizer-sites.txt`, the design of the open change
  `bounded-rust-calls`, which lists one of the calls.
- Roadmap: no entry; the finding "Entry points of the spill that no node
  calls" loses the call it names that leaves.
