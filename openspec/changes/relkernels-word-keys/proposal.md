## Why

`relkernels` is a crate meant for use outside Tessera. The maintainer
decided to publish it on crates.io as 0.1.0, when it moves to
`musivum/relblocks`. Its public API holds
`SetValue::WORD_KEYS`, an associated constant of the public trait
`SetValue`. It is the most keys of a set that a whole word of 64 rows
compares all with vector code: 64 for int4, 16 for int8.

The constant is a bound measured on two machines, not a promise to a
caller:

- no caller needs it: the trait says the crate alone implements it, and
  the crate alone reads it;
- the open change `whole-word-decisions` replaces it with a table
  that gives, for each count of keys, the least selected rows from
  which a whole word pays. While the constant is public, that
  replacement breaks the crate's API, after its first release a
  version 0.2.

The constant became public when `relkernels` was split from
`tessera-kernels`. The proposal of `whole-word-decisions` is older and
says that no public API changes; with the constant hidden, that is true
again. The maintainer decided on 2026-12-21 to hide it now, before the
first release.

## What Changes

- `SetValue::WORD_KEYS` leaves the public API by `#[doc(hidden)]`, as
  the trait's method `block_hits` already does. Its documentation says
  why it is hidden. The crate reads it as before: its value and its one
  use stay.
- The documentation of the module `set` describes the bound without
  naming the constant, and says, as that of `in_set` does, that a word
  is compared whole only where the target has the vector code and the
  column gives the word whole.
- The design of `relkernels` says why measured bounds stay out of the
  public API.
- The listing of the public API, `openspec/specs/relkernels/public-api.txt`,
  loses the constant's three lines.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement of `relkernels` names the constant. The change
declares `skip_specs: true`.

## Impact

- Code: `crates/relkernels/src/set.rs`, its documentation alone.
- **BREAKING** for a caller that reads `SetValue::WORD_KEYS`. None in
  Tessera does, and the crate is not published yet.
- Documents: `openspec/specs/relkernels/public-api.txt` and
  `openspec/specs/relkernels/design.md`.
- No header, setting, SQL suite, format or dependency changes.
