# spill-format: the architecture contract

`spill-format` is Tessera's side of the spill of the crate `relspill`:
the C API of `tessera/spill.h` and `tessera/runtime_spill.h`, the
runtime that does a spill's file input and output, the nodes that step
the crate's machines, and the planners that estimate the costs of a
spill. The crate keeps its own contract with its code, in
`musivum/relblocks`. These rules keep every decision of a spill in the
crate, so that each is written, tested and proven once. Each rule says
what must not happen and why; how the code is laid out is left to the
work.

## Rules

### One owner for each rule of a spill
Only the crate decides when a spill starts, which partition goes to
disk, how a level is planned, whether a partition is split or read in
pieces, which partitions are opened, and where each participant goes
next; no node of Tessera decides these or keeps a copy of their rules,
so that each rule is written, tested and proven once.
- **Checked by:** agent review — list every place in `nodes/`, the
  planners included, and in `runtime/` that compares a size, a count
  or a measure of memory, or tests a flag of a partition or a phase,
  to decide one of these, or that computes the partitions, the shift,
  the chunks or the bits of the hash of a level; each such place
  breaks the rule

## Forecast

### A merge join over sorted runs
A merge join whose inputs do not fit in memory sorts them through the
runs of `relspill`'s sort. This touches the node that steps the sort's
machine, which gets a second user, and the host of the runs, which the
sort's node keeps in its own state; no format.

### A host with another manager of temporary files
A database whose temporary files are not PostgreSQL's, such as a fork
with its own manager of work files, writes and reads the ranges the
crate gives through its own calls. This touches the file calls in
`runtime/spill.c` and the type of the set of files: the interface of
the spill's host, `tessera/runtime_spill.h`, carries it in its config
and three calls, and the join's node keeps one in its shared memory.
Nothing of the crate.

### A new kind of block
A new kind of block, such as the states of aggregates written as they
are, touches the code of Tessera that writes and reads such states and
the C API's codes of the kinds of block, beside the crate's format and
machine.

### A grouping by several processes that spills
A grouping whose processes share one table and spill it becomes the
second user of the crate's machine of a build by several processes.
This touches the node, beside the crate's machines; no format.
