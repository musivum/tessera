## Why

The crate `pg-regex`, which gives PostgreSQL's answers for regular
expressions, is about to get a repository of its own and a first
release, 0.1.0. After a release each break of its public API costs every
user a new version, and Tessera two pull requests. The API was read
twice, independently, as a user meets it. The fast calls over a batch
are sound. But several calls let a user go wrong without a word, and
some of the documentation promises what the crate does not keep or soon
will not:

- **An answer given up reads as no match.** The crate gives a string up
  where it cannot answer as PostgreSQL does, and the caller must ask
  PostgreSQL. The batch writes this state into the same type as a match,
  `Captures`. Its `get(0)` then gives `None`, as for a string without a
  match; a debug build fails an assertion there, though the spec says
  that no call panics.
- **Slots that were not answered look answered.** `find_batch` returns a
  count. Where the budget runs out, the slot of the string not finished
  may hold half a match, those after it still read as no match, and a
  loop over the whole array takes both for answers.
- **A missing fact looks like a form not taken.** A pattern whose
  letters' cases, or whose class `\d`, the caller did not give is
  refused as `RefusalKind::Form`, as a back reference is. The first can
  be cured by the caller, the second cannot. The comparison tool and the
  fuzz target tell them apart by the text of the reason.
- **The simple case is long.** A test of one string is
  `find(...)?.matched()?`, and `\d+` under the collation `C` needs its
  tables written out by hand.
- **Two ways to the same place, and a parameter with one value.**
  `Regex::new_without_groups` does what `with_options` does, and
  `Classes::with_ascii` takes any class, where only `alnum` works.
- **Promises that do not hold.** The documentation says that a string is
  finished "only under a budget of at least its own steps". A string can
  finish with less, as a unit of work that starts runs whole: a literal
  of 4 000 bytes is measured with a budget of 3. It also says that every
  group has a piece in every match, which ends once a quantified group
  such as `(a)?` is taken.

## What Changes

- **BREAKING** A batch answers into slots of a new type, `Answer`, whose
  one way in is `captures()`: an error for a string given up, `None` for
  no match, or the match. `Captures` is then always a match and keeps
  only `get`.
- **BREAKING** `Regex::find` gives `Option<Captures>` within its
  `Result`.
- **BREAKING** `find_batch` and `find_batch_from` return the slots they
  answered, as a slice, in place of a count. A slot made by
  `Answer::default()` and the slot of a string not finished read as
  given up, never as no match.
- **BREAKING** `RefusalKind` gains `MissingCases` and
  `MissingClass(Class)`, for facts the caller did not give.
- **BREAKING** `Regex::new_without_groups` leaves: `with_options` with
  `Options::without_groups(true)` is the one way.
- **BREAKING** `Classes::with_ascii(class, ranges)` becomes
  `with_alnum_over_ascii(ranges)`.
- **BREAKING** `Replacement::write` loses its parameter `length`, which
  served one comparison with the buffer's length. Tessera's entry points
  make that comparison themselves.
- `Cases::c()` and `Classes::c()` give the facts of the collation `C`,
  ready, checked against those PostgreSQL gives.
- The parameter `start` of `find_batch_from`, `matches` and
  `replace_every` is named `start_chars`, as it counts characters while
  every bound is in bytes.
- The documentation says what a later version may change: a group may
  take no part in a match, the number of steps, the place of a refusal
  that stays, its text, and which strings past ASCII are given up.
- The texts of the crate and of its tool name no host project, but for
  the crate's address. The requirement "A crate of its own" says "no
  code of its callers" in place of "no crate of Tessera"; what it
  promises stays.

No pattern is taken or refused otherwise, no answer changes, and no call
does other work. Tessera's C API, its SQL behavior and the crate's
version, never published, stay.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pg-regex`: eight requirements. New: "The facts of the collation C".
  Changed: "Calls over a batch without memory" (the slots answered, an
  answer given up is never read as no match), "Errors, never panics"
  (the kinds of a refusal, a buffer too small), "Patterns compiled for a
  test of a match" (one constructor), "The budget of a call" (what it
  says of strings finished), "Patterns compiled with the classes of a
  collation" (a name), and "Constraints in a pattern" and "Any character
  in a bracket expression and by its code" (the kinds of their
  refusals).

The requirements of `regexp-functions` keep their words.

## Impact

- Code: `crates/pg-regex` (the answers, the calls over a batch, the
  refusals, the facts of a collation, its tests, its fuzz target, its
  README) and `tools/pg-regex-check`. In `tessera-capi`, the one caller
  in production, `src/c/regex.rs`, and the tests that compare it with
  the crate, `tests/text.rs`.
- Public headers, settings, SQL behavior, SQL suites, formats: none.
- Specs: `openspec/specs/pg-regex/`, its `public-api.txt` and its
  contract's forecast; names of calls in the design of
  `regexp-functions`.
- The change that moves the crate to its own repository,
  `pg-regex-repository`, follows this one. Its plan says that the API
  does not change before 0.1.0, and is edited to start from here.
- Roadmap: no entry stands for this change. Entries that name a call
  that leaves are edited.
