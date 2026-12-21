# hash-table: the architecture contract

`hash-table` is Tessera's side of the hash table of the crate
`relhash`: the C API of `tessera/table.h` over the crate, and the nodes
that build, probe and spill tables through it. The crate keeps its own
contract with its code, in `musivum/relblocks`. These rules keep
Tessera's code a caller of the crate, so that the crate's checks cover
every table Tessera reads. Each rule says what must not happen and why;
how the code is laid out is left to the work.

## Rules

### References checked by the crate
Every reference into a table, whether the caller passed it or the call
read it, is checked by the crate before it is followed, and code
outside the crate reaches a table's bytes only through the crate's
calls and the records and payloads they return, but that it may read a
chunk, and write a chunk it makes before a table links it, taking each
field at the offset and in the unit the crate publishes, copying other
bytes without a meaning, and following and checking no reference; so
the checks of references live, and are proven, in one place, none is
skipped or done twice, and a change of the layout reaches every reader
and writer.
- **Checked by:** agent review — list every place outside the crate
  that reads or writes a table's index, chunks or records other than
  through the crate's calls and what they return, and every check of a
  reference there; each one fails the rule, but for a read of a chunk,
  or a write of a chunk made before a table links it, field by field at
  the offsets and in the units the crate publishes (in C, by macros
  that the check of the layout ties to the crate) with no reference
  followed or checked, and for a test that damages a table on purpose
  to show a check of the crate, at the offsets the crate publishes
  where its language has them

### The masks of rows are the crate's
The masks that choose the rows of a batch are defined once, in
`relhash`: no crate of Tessera defines a mask of its own but
`tessera-capi`, whose one type mirrors the C API's mask and is turned
into the crate's type at its edge. The C API describes the crate's
layout, so that one type, with one set of checks, crosses the boundary
of the crate.
- **Checked by:**
  `.github/scripts/check-masks.sh::no crate but relhash defines a mask of rows`;
  `crates/tessera-capi/src/c/mask.rs::layout_matches_the_header`;
  `crates/tessera-capi/src/c/mask.rs::invalid_masks_are_rejected`;
  `crates/tessera-capi/tests/c_api.rs::filter_narrows_the_mask_and_reports_success`;
  `include/tessera/kernels_layout.h::TESS_PROBE_ROW_MASK_SIZE`

## Forecast

### Keys of more kinds
The table keeps a key as words of 64 bits compared bit for bit, so a
key of another kind, such as short text kept whole, touches no module
of `relhash`. It touches the kinds of the C API's keys, their reading
from a column, and the nodes' header of key kinds: one interface, and
no other code of a node.

### Wider counters
The filter of counters of `relhash` counts in bytes, to 255. Counters
of more bits, or a byte that counts by steps, touch its C entry points
and the node that sizes and probes them: no table, no other filter and
no format.

### Removing records
Records of a table are only appended. Removing them touches the C API
and only the node of Tessera that removes, beside the crate's calls of
one writer.
