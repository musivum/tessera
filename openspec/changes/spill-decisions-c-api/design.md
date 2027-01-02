# Design

## Context

A table that outgrows its memory **spills**: it splits into
**partitions** by bits of the hash, and partitions go to disk one by
one. Four parts take part in it here:

```
 nodes/           a grouping, a join, a build by several processes
   |              reports an event, does the action it gets
   v
 tessera/spill.h  the machines: tess_group_*, tess_join_*,
   |              tess_shared_build_*        ── they decide
   |
 tessera/table.h  the words of a spill and the counters of a build:
   |              tess_table_spill_*, tess_build_*
   v              ── they count and read, and six of them decide too
 relspill         the crate behind both
```

A **machine** holds the state of one spill and answers each event with
the next action, such as "write partition 3". The **words** of a spill
hold the bytes and the records of each partition and which of them went
to disk; a machine reads and marks them, and the processes of a parallel
join share them.

The six calls are the steps that a node took by itself before the
machines came. They were looked for in every C file: no node and no part
of the runtime calls them through the table of operations, and one test
module calls them by name. The tests of `tessera-capi` are their other
callers.

## Goals / Non-Goals

**Goals:**

- One place in the C API decides a spill: the machines.
- Tessera builds over a `relspill` that closes the functions behind the
  six calls.
- What the tests show of the calls that stay is still shown.

**Non-Goals:**

- No node changes, and no rule of a spill.
- Taking `relspill` 0.2.0: this change is complete over 0.1.0, which
  offers both ways.

## Decisions

### What leaves

Each call, and what takes the decision in its place:

- `tess_build_step`: `tess_shared_build_step`, which steps the same
  phases and decides the spill between them.
- `tess_table_spill_split`: the three machines, when a table first
  passes its memory, or a grouping when its node asks it to spill.
- `tess_table_spill_evict`: the three machines, after a batch, and that
  of a join also when its inner side ends.
- `tess_table_spill_splits`: the machines of a join and of a grouping,
  for a partition read back.
- `tess_table_spill_start` and `tess_table_spill_take_alone`: the
  machine of a build, the first as a participant begins to probe, the
  second as it goes round the partitions on disk.
- `TessSpillWeights`: the weights are plain fields of `TessJoinParams`,
  `TessGroupParams` and `TessSharedBuildParams` already.

### What stays

- `tess_build_counters_init`, `tess_build_take_chunk`,
  `tess_build_report`, `tess_build_add_duplicates` and
  `tess_build_totals`: a node counts its build by them.
- `tess_round_step`, and `tess_build_stop` for the participant it
  steps: a round over one partition has no machine of its own. The
  comment of `tess_round_step` says today that it works as
  `tess_build_step`; it gets a text of its own, with what a reply is
  and which states are refused.
- `tess_build_stopped`: the last participant to leave a table or a round
  reads the mark of a stop by it.
- `tess_table_spill_words`, `_init`, `_partitions`, `_add_bytes`,
  `_records`, `_take_file` and `_flags`: a node makes the words, counts
  in them and reads them.
- `tess_table_spill_evictions`: it reads a count. No node calls it
  today; see "What we do not do".
- `TessBuildParticipant` and the phases of a build: a round uses the
  first, and the nodes compare a barrier's phase with the second.

### The version of the table of operations

A node reaches the kernels by a table of pointers, `TessKernelOps`. Its
fields come from one list. A new call is a new last field, which a
module built before does not see. Here fields leave the middle, so every
later pointer moves.

`TESS_KERNEL_OPS_ABI_VERSION` stays 0 all the same. `docs/bridge.md`
("Version zero") says what 0 means: a development ABI without a promise,
which the first public release replaces by a stable version. Until then
the modules of one build are installed together, and no one outside
builds against Tessera.

The bridge and the runtime still compare the size of the table. A node
built before asks for more operations than the new kernels have, and is
refused. Kernels built before have more than a new node asks for, and
are not: the node would call the wrong function. Only an installation
mixed from two builds meets this.

- **Refused: raise the version to 1.** It would refuse that mixture too,
  but make this table the one exception to the rule of version zero.
- **Refused: keep the fields, as NULL or as functions that fail.** The
  bridge requires every operation, and the modules come from one source
  tree and are installed together, so nobody gains from the old places.

`TESS_KERNELS_ABI_VERSION`, of the static library, stays: the library
and the header that describes it are built together, and the layouts of
the structs that stay do not change.

### The numbers of the layout checks

When the kernels' module loads, it compares sizes and offsets by number
with those the Rust side was built with. `TessSpillWeights` has the
numbers 11 and 12, and the last eight of all. The last ones go. 11 and
12 become numbers of nothing: both sides give 0 for them, as for any
unknown number, and the numbers after them keep their meaning. A test of
the kernels' module counts the numbers, and its count falls by eight.

### Where the two rules are told

Today the comments of `TessSpillWeights`, `tess_table_spill_evict` and
`tess_table_spill_splits` say which partition goes to disk and when a
partition splits, and the parameters of the machines refer to them. The
rules move to one comment of `tessera/spill.h`, before the first
machine: both rules, each weight by the name of its field, what 0 means,
and that a weight below zero or not finite is refused. The three structs
of parameters refer to it.

The design of `hash-table` and `docs/spill.md` tell the rules by the
names of the calls. They name the machines instead. Their links to
`relspill` name the tag of 0.1.0 and stay, until Tessera takes another
version.

### Another participant in a test

Two things can be shown only after a split: what the calls that read the
words answer, and what a machine does when another process has sent a
partition. Today a test makes the split and the sending by hand.

It will run a second machine over the same words, as another process
does. To split, the machine attaches, is told of a batch past the
budget, answers that the table splits, is given the count of partitions,
and is told that its host took its level of them. To send a partition, its
weights start at 0, so that any byte in memory passes them. The test
counts one byte on the partition it names, tells the machine of a batch,
gets the action that sends that partition, takes the byte away and says
that it is sent. The Rust tests share one helper for both.

The C test module shows less: it keeps the counters, the budget, the
phases of a round and the filter, and drops what needs a split. The
Rust tests show that, and the nodes call the same functions from C in
the suites of the joins.

What the tests that go or change showed, and where it is shown then:

- Which partition the weights choose, and when one splits: the tests of
  the rules and the machines in `relspill`, which its spec names.
- A weight below zero or not finite is refused: the `init` of each
  machine, in the tests of its entry points here, which get both cases.
- The participants start at different partitions, and one partition is
  taken whole once: the same spec's "Taken once". Both are the machine's
  work, and no call of Tessera shows them any more.
- The order of a build's steps for one participant, and the flag of a
  partition taken whole:
  `a_participant_alone_builds_a_table_that_splits_by_the_entry_points`.
- An attach past the last phase of a build is refused:
  `the_shared_build_entry_points_refuse_what_is_no_step`, which gets the
  case.
- A state no step makes, and a stop marked only in the probe: the same
  tests, over a round's participant.
- Bytes counted in a process's own words, and the flags of a partition
  past those in force refused: the test of the words, which gets both.

## What we do not do

- **The other calls that no node makes**: `tess_table_spill_evictions`,
  `tess_spill_pack`, `tess_spill_unpack`, `tess_spill_columns_pack` and
  `tess_spill_columns_unpack`. They decide nothing, and `relspill` keeps
  the functions behind them. Tests check the formats through the last
  four, and the runtime refuses a table of operations without
  `tess_spill_unpack`. The roadmap holds them as a finding of its own.
- **A check that no call decides.** A script can compare the names of
  the entry points with the reviewed list, as CI does, but cannot tell
  what a new one decides. The review of that list does.
- **A machine for a round.** It would be a new part of `relspill`.

## Risks / Trade-offs

- [A module outside this repository calls one of the six] → it does
  not compile against the new header, and one built before is refused by
  the size of the table. None is known.
- [A check of what stays is lost with a test that goes] → the list
  above, and the mutants of the changed lines.
- [The change `bounded-rust-calls` rests on a bound of a call that
  goes] → the line of that bound names the machines beside it, whose
  steps do the same work; the call's name leaves the line.

Nothing is measured: no node changes, and the code of every entry point
that stays is the same.

## Files

- `include/tessera/table.h`, `include/tessera/spill.h`,
  `include/tessera/kernel_ops_list.h`, `include/tessera/kernels_layout.h`.
- `crates/tessera-capi/src/c/shared_spill.rs`,
  `crates/tessera-capi/src/c/table.rs`,
  `crates/tessera-capi/src/c/mod.rs`.
- `nodes/hashjoin_spill.c`: a comment.
- `.github/entry-points.txt`, `.github/sanitizer-sites.txt`: the lines
  of the calls.
- `openspec/specs/hash-table/spec.md`,
  `openspec/specs/hash-table/design.md`, `docs/bridge.md`,
  `docs/spill.md`, `docs/nodes.md`, `openspec/roadmap.md`,
  `openspec/changes/bounded-rust-calls/design.md`.

## Tests

- `crates/tessera-capi/tests/spill.rs`,
  `crates/tessera-capi/tests/table.rs`,
  `crates/tessera-capi/tests/build.rs`,
  `crates/tessera-capi/tests/join.rs`,
  `crates/tessera-capi/tests/group.rs`.
  The test that holds the word at the trailer of a set's file takes the
  crate's constant for it, which the next `relspill` changes.
- `test/tessera_table_test.c`, run by the suite `table`, and the count
  in `test/expected/kernels.out`.
