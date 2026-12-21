## Context

`SetValue` is a public trait of `relkernels` that the crate alone
implements, for int4 and int8. It carries two items: the constant
`WORD_KEYS`, public, and the method `block_hits`, hidden by
`#[doc(hidden)]` because it takes a type no other crate can name. CI
compares the public API with its listing,
`openspec/specs/relkernels/public-api.txt`, which holds the constant
on three lines. Nothing outside `set.rs` reads it.

## Goals / Non-Goals

**Goals:**

- The constant out of the public API before the crate's first release.
- No change of a value or of a path of the code.

**Non-Goals:**

- A new bound: `whole-word-decisions` measures and replaces it.
- Publishing the crate, and the design's paragraph that still lists
  publishing among what was not done: the change that moves the crate
  to `musivum/relblocks` rewrites both.

## Decisions

### `#[doc(hidden)]`, as `block_hits`

`cargo public-api` leaves hidden items out of the listing, as it
already leaves out `block_hits`. `cargo-semver-checks` 0.52 treats a
hidden item as outside the API: it reports the hiding itself
(`trait_associated_const_now_doc_hidden`), which costs nothing before a
first release, and accepts a later removal of the hidden constant
(tried: "no semver update required").

Refused:

- A private supertrait that holds the constant: more code, and the
  same outcome.
- A function in place of the constant: the same question of the API.
- Removing the constant now: `whole-word-decisions` removes it with
  the measurements that replace it.

## Risks / Trade-offs

- [A caller outside Tessera may still name a hidden item] → the
  documentation says the bound is not promised and may change in any
  version.
