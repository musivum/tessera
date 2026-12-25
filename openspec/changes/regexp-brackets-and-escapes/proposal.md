## Why

A **bracket expression**, as `[a-z_]`, matches one character out of a
set. The crate `pg-regex` takes only a part of what PostgreSQL reads in
one. A range must join two ASCII letters of one case or two digits. A
`\` may only begin a class, as `\d`. A `[` may not be a plain member.
The crate also takes no character written by its code, as `\x41`. It
refuses any other pattern, and the step of `kernels/regexp.c` then
leaves the rows to the core's function, a row at a time, also inside
Tessera's batch nodes. So these everyday patterns are refused today:

- `regexp_replace(s, '[^\x00-\x7F]', '', 'g')`, which removes the
  characters beyond ASCII, at its `\`: "a member the forms leave out";
- `s ~ '[а-яё]+'`, a word of Cyrillic letters, and `[À-ÿ]`, at the
  range: "a range the forms leave out"; `[A-z]` and `[^ -~]` too;
- `[\[\]]`, `[a\-z]` and `[^\]]`, where `\` takes the special meaning
  from a character; `[\n\t ]`;
- `\x41` and `\u00e9`, at the `\`: "an escape the forms leave out".

The same sets written another way are taken already: `[^[:ascii:]]` for
the first, and `[абвг...]` with every letter written out for the second.
So the automata need nothing new. Only the parser stands in the way.

Where the crate takes a pattern, it costs fewer cycles than the core.
The last count of the family `regexp`
(`docs/benchmarks/2026-12-10-regexp-constraints`) gives, in cycles a
row, the core against the crate: 1 943 against 873.9 for a trim with
`g`, and 2 408 against 294.7 for `regexp_anchor_branch`. The patterns
of this change have no count yet. The measurement plan adds them, each
beside a twin, the same set written in a way the crate takes today.

The change takes up the roadmap's entry `regexp-brackets-and-escapes`,
which the maintainer asked for on 2026-12-03.

## What Changes

- `pg-regex` takes a range `x-y` of any two characters, `x` not after
  `y`, as `[а-яё]`, `[A-z]`, `[^ -~]` and `[+--]`. A range holds every
  character whose code lies between its ends, under any collation.
- `pg-regex` takes inside a bracket expression every escape of one
  character it takes outside one, as a member and as an end of a range:
  `[\[\]]`, `[a\-z]`, `[\n\t]`, `[^\x00-\x7F]`. It takes a `[` as a
  plain member where no `.`, `=` or `:` follows it, as `[[(]`.
- `pg-regex` takes these escapes of one character, in a bracket
  expression and outside one: `\xh...`, `\uhhhh` and `\Uhhhhhhhh`, a
  character by its code in hexadecimal digits; `\0`, `\0o` and `\0oo`,
  by its code in octal digits; `\a`, `\b`, `\B`, `\e`, `\f` and `\v`;
  and `\` before any character that is not an ASCII letter or digit, as
  `\é`. `\b` is a backspace in PostgreSQL, not a bound of a word.
- Without regard to case, a range beyond ASCII needs the lower and the
  upper case of each of its characters. The step puts them into the
  table of cases it builds for a compiling today, while the table's
  bound of 4 128 rows holds them. Cyrillic, Greek and Latin ranges fit.
  A longer range, as the 20 992 Chinese characters `[一-鿿]`, stays with
  the core without regard to case, and is taken with regard to case.
- The crate walks the rows of a range's cases once, and with regard to
  case walks nothing, so that long or repeated ranges do not slow a
  compiling down. No limit of the crate changes.
- The corpus gains a **world of brackets**: every bracket expression of
  up to four of thirteen tokens, with PostgreSQL's answer for each.

What stays with the core: collating elements, `[[.hyphen.]]`, and
equivalence classes, `[[=a=]]`; `\cX`; `\1` to `\9`, which PostgreSQL
reads as a back reference or an octal code by the groups before it; a
code that is no character of Unicode, as `\ud800`; and, without regard
to case alone, a character beyond ASCII written by its code.

No signature, setting, format or public item changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pg-regex`: the forms of a pattern it takes gain the ranges of any two
  characters, the escapes of a character in a bracket expression, and
  the characters written by their codes.
- `regexp-functions`: the patterns with these forms are computed in
  batches, without regard to case where the table of cases holds the
  characters of their ranges.

## Impact

- `crates/pg-regex`: the parser (`src/parse.rs`), and the documentation
  of `Regex::new` and `Regex::with_options` (`src/lib.rs`); the unit and
  property tests, the gate of compiling times, the fuzz target, the
  corpus. `openspec/specs/pg-regex/public-api.txt` does not change.
- `tools/pg-regex-check`: the recognizer of the forms, the world of
  brackets, the world of case, the list written by hand, the live
  comparison.
- `kernels/regexp.c`: the characters of the table of cases
  (`regex_cases`).
- Public headers: `include/tessera/text.h`, a comment alone. No setting.
- SQL suites: `test/sql/types.sql`, `test/sql/source_scan.sql`,
  `test/sql/kernels_module.sql` with
  `test/tessera_kernels_module_test.c`, and
  `test/greengage/sql/regexp.sql`, the one that asks PostgreSQL 12.
- `tools/tessera-crosscheck/src/generate.rs`, `bench/pg/regexp.sql`,
  `docs/kernels.md`, `docs/limitations.md`.
- Contracts: no rule changes. The change stays within the forecasts of
  `pg-regex` and `regexp-functions` (see the design, decision 7).
- The roadmap: the entry `regexp-brackets-and-escapes` names the change
  and leaves at the close.
