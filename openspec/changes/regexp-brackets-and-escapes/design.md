## Context

`pg-regex` is a crate that answers as PostgreSQL's regular expressions
do, or refuses the pattern. Tessera calls it over a batch of strings. A
refused pattern goes to PostgreSQL's own function, the **core**, a row
at a time. So a refusal is always safe, and costs speed alone.

A pattern passes three stages in the crate:

```
 pattern        parser            automata             answers
"[а-яё]+"  ->  set of ranges  ->  over the bytes  ->  the match of
               of characters      of UTF-8            each string
               ^^^^^^^^^^^^^
               this change
```

The parser turns a bracket expression into a set: a list of ranges of
characters, sorted and joined. The stages after it take any such set.
They take `[^[:ascii:]]` and the classes of Unicode, of hundreds of
ranges, today. So this change is in the parser, and in the step that
gives the parser the cases of characters.

How PostgreSQL reads these forms (`lexescape`, `lexdigits` and the state
`L_BRACK` of `regc_lex.c`; `brackpart` of `regcomp.c`; `range` and
`allcases` of `regc_locale.c`) is the same in PostgreSQL 18, 19 and
master, whose code of these functions differs in names alone.

PostgreSQL 12, under Greengage 7, reads the new forms the same way, and
classes in brackets another way. It puts `[:alnum:]_` in the place of
`\w` and reads on, so `[\w-z]` is a class and the range `_` to `z`
there, and an error on 18 and later. `[\D]` is an error on 12. The crate
refuses `[\w-z]`, and the core computes the first rows of a pattern
before the crate does, so an error of 12 is raised. Neither gives a
wrong answer.

## Goals / Non-Goals

**Goals:**

- The everyday patterns of the proposal computed in batches, with
  PostgreSQL's answers.
- No change of the machine code of the calls over strings, and no
  pattern taken today refused.
- The smallest change: no new item of the crate's API, no new field or
  bit of the C API.

**Non-Goals:** the forms listed under "What we do not do".

## Decisions

### 1. The escapes of one character

| Escape | Character |
| --- | --- |
| `\n` `\r` `\t` | as today |
| `\a` `\b` `\e` `\f` `\v` | U+0007, U+0008, U+001B, U+000C, U+000B |
| `\B` | a backslash |
| `\x` and 1 to 255 hexadecimal digits | by its code |
| `\u` and 4, `\U` and 8 hexadecimal digits | by its code |
| `\0` and up to 2 octal digits more | by its code |
| `\` and a character not an ASCII letter or digit | that character |

Three traps of PostgreSQL's reading, each a case of the tests:

- `\x` is **greedy**. It reads every hexadecimal digit that follows, so
  `\x41b` is one character, U+041B, and not `A` and `b`. It stops after
  255 digits.
- PostgreSQL keeps the code in 32 bits and lets it overflow, so
  `\x100000041` is `A` there. The crate refuses a code past U+10FFFF
  and a surrogate, U+D800 to U+DFFF: no string of valid UTF-8 holds
  one, and no user means one.
- `\b` is a backspace, though other engines read it as a bound of a
  word. `\bword\b` is taken and matches as in PostgreSQL: almost never.

`\1` to `\9` stay refused. PostgreSQL reads them as a back reference or
as an octal code by the count of the groups before them. `\cX` stays
refused: it takes any next character, also a `\`, which would make the
step's scan of a pattern for classes (`regex_classes_named`) miss a
class, and nobody writes it in a query.

### 2. The members of a bracket expression

The parser reads a member as PostgreSQL's lexer does:

```
member  =  \ and an escape of one character     that character
        |  \ and d s w D S W                    a class, as today
        |  [ and one of  . = :                  [:name:] as today,
        |                                       the rest refused
        |  [ before anything else               a plain [
        |  - by its place, as today             a plain -
        |  any other character                  itself
range   =  member - member     both of one character, first <= last
```

- An escaped character is never special: `[\]]` holds `]`, `[a\-z]`
  holds `a`, `-` and `z`, and `[\^a]` holds `^` and `a`.
- A `-` right after the `-` of a range is its end: `[+--]` is `+` to
  `-`. A `]` there closes the expression, so `[a-]` holds `a` and `-`.
- `]` first may begin a range, `[]-a]`, and so may `-` first, `[--/]`.
- A class at either end, as `[\w-z]` and `[a-\d]`, and a range with its
  ends out of order stay refused: PostgreSQL raises an error.

A range holds every character whose code lies between its ends. No
collation changes that (`range` with no flag `i`), so `Regex::new` takes
ranges too. PostgreSQL reads a code as a number, and a range across the
surrogates, as `[\x00-\U0010FFFF]`, holds codes no string has; the crate
leaves them out, with the same answers.

The code: `escape` gains the codes and the letters, and loses its
condition of ASCII; `bracket` calls it for a `\` in place of a search
for a class alone; `range_taken` becomes `lo <= hi`;
`bracketed_escape` goes. Some 60 lines, most of them for the digits.

### 3. Without regard to case: the rows of a range

PostgreSQL compiles a range under the flag `i` as the range itself and
the lower and the upper case of each of its characters. The crate does
so already for ASCII. It asks its caller for a row for each character,
of the character and its two cases (`Cases`), and refuses a pattern
with a character that has no row. Today the step gives the rows of the
pattern's own characters and of ASCII, so `[а-я]` would lack `б`.

**Will be.** The step reads the pattern once more as a list of
characters, with the `\` that begins each escape left out, so that of
`\\` one stays. Where it meets `x-y`, with `y` after `x` and beyond
ASCII, it notes the range. It sorts and joins the ranges with ASCII and
the pattern's own characters, so that each character counts once. If
they are at most 4 128, today's bound of the table, each gets a row. If
they are more, the table holds today's rows alone, and the crate refuses
the pattern where it lacks one. The bound stays, so the C API does not
change. Surrogates are no characters: they get no row and do not count,
as the C API refuses a table with one.

| Range | Characters | With `i` |
| --- | --- | --- |
| `[а-яё]` | 33 | the crate |
| `[À-ÿ]` | 64 | the crate |
| `[Ѐ-ӿ]` | 256 | the crate, also written many times |
| `[^\x00-\x7F]` | 128 | the crate, as ASCII has its rows |
| `[一-鿿]` | 20 992 | the core |
| `[\u0430-\u044F]` | 32 | the core, as its ends are codes |

The scan does not parse. It may note a range no bracket holds, as `а-я`
outside brackets. That costs rows, two calls of the mapping each, and
may send a pattern to the core that would have fitted. It never misses a
range whose end is written as itself: a start written by its code reads
as a character of ASCII, whose rows are always there, and the range
noted holds the true one. It does not read codes, so a character beyond
ASCII by its code has no row, but where the pattern holds the character
elsewhere. The crate then refuses the pattern and the core answers. No
miss gives a wrong answer, as the crate looks up every character it
folds. At most 4 128 rows make some 8 300 calls of the mapping a
compiling; the probe of one class over Unicode, which the step makes
today for `\w`, makes 1.1 million.

In the crate the folding of a range changes. Today it looks up each
character by itself and keeps both its cases. It will find the first
row of the range once and check that the range's rows are all there: the
rows ascend, so they are there where the first is the range's start and
the last, as many rows on as the range has characters, is its end. Then
it walks them, and keeps only the cases that lie outside the range, as
PostgreSQL does. With regard to case it walks nothing.

Refused ways:

- **The whole mapping of a collation**, some 2 900 characters that have
  another case, with a promise that every other character has none. It
  takes ranges of any length. It costs a new item of the crate's API, a
  new bit of the C API, and a probe of 1.1 million characters a
  compiling or a cache of it. Only long ranges under the flag `i` gain.
- **A larger bound of rows.** It changes a constant of the C API, for
  Chinese ranges under a flag that means nothing for them.
- **Every range with `i` left to the core.** It saves some 30 lines of
  C and loses `~* '[а-яё]+'`, the use the roadmap names.
- **Codes read by the step too**, for `~* '[\u0430-\u044F]+'`. It needs
  a second reader of `\x`, `\u` and `\U`, in C, with the greedy digits
  and the overflow of decision 1 to get right, for a rare way to write a
  pattern. With regard to case the crate takes it.

### 4. The time of a compiling

The crate aims to compile or refuse a pattern in a tenth of a second.
Ranges could break that in two places.

**The folding of ranges.** A pattern has at most 1 000 characters, so
some 330 ranges. A prototype of decision 3's walk, on one machine, an
Apple M5 Pro, took for the parsing and building of

- 330 times the range of all of Unicode, with regard to case: 247 ms
  before, under 0.1 ms after;
- 330 times a range of 4 000 characters, by a table of 4 128 rows, the
  worst the step can give: 74.5 ms before, 0.9 ms after.

A caller in Rust may give a table of any size, so a pattern of such
ranges walks up to 330 times that table. Tessera cannot. The
documentation of `Options::case_insensitive` says so.

**The automata of large sets.** An earlier draft counted a pattern with
a range beyond ASCII by the **measure**, the estimate that refuses many
copies of a class past 5 000. A sweep of such patterns by the prototype
showed that this limit does not catch the slow ones:

| Pattern | Time | Measure |
| --- | --- | --- |
| 330 ranges of four-byte characters | 23 ms | |
| the 33 Cyrillic letters, `{1,255}` | 4 ms | 765 |
| 35 wide ranges past U+FFFF, `{1,12}` | 311 ms | 2 100 |
| today: 70 characters past U+FFFF, `[^...]{1,6}` | 240 ms | 2 124 |

The last row is a pattern the crate takes **today**, with no range: 70
characters spread over the planes past U+FFFF, negated and counted. So
the gap is not new; ranges make it easier to write and a third longer.
Seventy emoji of one block in the same pattern take 6 ms.

So the change adds no limit. The memory limits of the automata, which
hold already, end every pattern tried within 330 ms. The gate, the test
that times compilings, gains the patterns above with a pin each, taken
or refused. The gap goes to the roadmap's "Not placed". The maintainer
decided so.

### 5. What we check against PostgreSQL

The risk of the change is one: to read a bracket expression otherwise
than PostgreSQL does. The traps are in the lexer, in what `-`, `]`, `[`
and `\` mean by their place. They show on short patterns, so a small
world searched whole finds them.

- **The world of brackets**, a new file of the corpus. Its patterns are
  `[` and one to four tokens and `]`, of the thirteen tokens `a`, `z`,
  `-`, `]`, `[`, `^`, `\]`, `\-`, `\\`, `\x5D`, `é`, `\u044F` and `\d`:
  30 940 patterns, `\d` by the digits of `C`. For each the file holds
  PostgreSQL's error, or which of a list of strings it matches. The
  strings are some twenty single characters and the pairs of `a`, `z`
  and `-`, for patterns of two brackets, as `[a][z]`. Among them are
  U+05DA, U+5DAA and U+5DAAA, which `\x5D` before one, two or three `a`
  means. The crate must refuse each error, and give the same strings for
  each pattern it takes; and it takes each one the recognizer, written
  apart from its parser, calls a form. The file is some 1 to 2 MB, as
  the others.
- **The worlds of refusals** are made again: `\a`, `\0`, `[[]` and
  others change from refused to taken. The recognizer learns the forms
  first, so each change of a letter in the files is one it expects.
- **The worlds of case** gain the atoms `[ǅ-ǅ]`, `[à-þ]` and `[Ā-ſ]`,
  396 patterns in place of 360, and the strings `i`, `I`, `ı`, `İ`, `à`,
  `À`, `ÿ` and `Ÿ`. `[Ā-ſ]` holds `ı`, `İ` and `ſ`, so without regard to
  case it also matches `I`, `i` and `S`, characters of ASCII, under
  Unicode's mappings.
- **The tables of cases of the tool** hold today the characters written
  in its patterns and strings, and it finds a case only among those. It
  will add the characters between the ends of each range, their lower
  and upper cases as candidates, and a row for U+0000, which it cannot
  ask PostgreSQL for, as no `text` holds it.
- **The list written by hand** gains the patterns of the proposal, the
  traps of decision 1, each escape of its table against its own
  character, and the edges of decision 2. `[ǅ-ǅ]`, which it keeps as
  refused, moves to those taken. Under `C`, which gives `ǅ` no other
  case, `[ǅ]` matches `ǅ` too; under Unicode's mappings `[ǅ-ǅ]` alone
  does.
- **The live comparison** and the property tests draw ranges beyond
  ASCII and escapes among their atoms. `tessera-crosscheck` gains five
  patterns.
- In SQL the suites compare the calls with Tessera on and off, and the
  test module checks which rows the crate computed.
- **PostgreSQL 12** answers in `test/greengage/sql/regexp.sql` alone.
  The suite gains `[а-яё]+`, `[^\x00-\x7F]`, `[\[\]\\-]`, `[+--]`,
  `\x41b` and `~* '[а-я]+'`, with Tessera on and off.

### 6. What the calls over strings cost

Nothing changes there: the automata of a set do not depend on how it was
written. With regard to case `[^\x00-\x7F]` and `[^[:ascii:]]` make the
same parsed pattern. A unit test says so for each twin of the
measurement plan. So the count below confirms an equality, and tells
what the core cost before.

Without regard to case the two differ, and no shortcut may join them. A
range gains the cases of its characters, and a class does not. Under a
Turkish collation the upper case of `i` is `İ`, so `[^\x00-\x7F]` does
not match `İ` and `[^[:ascii:]]` does. A unit test holds this, by a
table with that row.

### 7. The contracts

No rule changes. "PostgreSQL's answer or a refusal" gains the test of
the world of brackets among its checks.

The forecast of `pg-regex` names the parser, the recognizer, the corpus
and the measure for "the cases of the characters of a range beyond
ASCII" and for a pattern's forms. The change touches those, but for the
measure, and no more.
The forecast of `regexp-functions` expects for it new fields and a bit
of the C API. The change needs neither, as the table of cases holds the
rows. The close corrects that item.

## Was and will be

| | Was | Will be |
| --- | --- | --- |
| A range | two ASCII letters of a case, or digits | any two characters |
| `\` in brackets | a class alone | a class or one character |
| `[` in brackets | `[:name:]` alone | also a plain member |
| Codes | refused | `\x` `\u` `\U` `\0` |
| Rows of cases | the pattern's and ASCII | also those of its ranges |
| A range's cases | a search for each | one walk of its rows |

## What we do not do

- **Collating elements and equivalence classes**, `[[.hyphen.]]` and
  `[[=a=]]`. PostgreSQL knows some 90 names of characters and no real
  equivalence. They would need a copy of its table for a syntax that
  hardly any query uses.
- **`\cX`, `\1` to `\9`** (decision 1).
- **A character beyond ASCII by its code, without regard to case**
  (decision 3).
- **A plain `]` or `}` outside brackets**, as in `"a"}`. PostgreSQL takes
  them. Nobody asked; it would be a small change of its own.

## Risks / Trade-offs

- A bracket expression read otherwise than PostgreSQL reads it → the
  world of brackets, whole, on 18, 19 and master; on 12 a few queries.
- Wrong cases for a range → each row comes from the same call of the
  core as today's rows; the test module compares the rows with the core.
- A compiling of up to a third of a second by dozens of wide ranges past
  U+FFFF under a count → accepted, once a pattern, as today's gap of the
  same kind (decision 4). The target, Linux on x86-64, may be slower.
- A long range under `i` stays slow → documented in
  `docs/limitations.md`.

## Measurement plan

The tool is `cargo ab` with `pg_pmu`, the family `regexp`, cycles first
and instructions beside, the base the commit of task 2.1, on an idle
machine after the maintainer's word. Each run takes five minutes at
most. Three new cases over `bench_regexp_scripts`, 200 000 strings of
many scripts, each beside a twin taken at the base:

- `regexp_ascii_g`: every `[^\x00-\x7F]` replaced by nothing, under
  `"C"`; its twin `regexp_ascii_named_g`, `[^[:ascii:]]`.
- `regexp_range`: a filter by `[а-яё]{5}` under `"C"`; its twin
  `regexp_range_spelled`, the 33 letters written out.
- `regexp_ci_range`: the same by `~*` under `pg_c_utf8`; its twin
  `regexp_ci_range_spelled`.

The controls: `regexp_q29`, `regexp_g_path`, `regexp_filter_path` and
`regexp_ci_g_path`.

Thresholds, in cycles:

- each new case within 5 per cent of its twin;
- each new case at most 0.7 of its base;
- each control within 3 per cent of its base, its instructions within 1.

`tessera-bench --disasm --module kernels` shows no loop over strings
changed. Where it does, that is a finding before any count.

## Probe

A server of PostgreSQL master, asked on 2026-12-17 by some sixty queries
of `regexp_like`, gave the answer this design expects each time: the
escapes of decision 1, the greedy `\x41b`, the stop after 255 digits and
the overflow of `\x100000041`; the edges of decision 2, `[+--]`,
`[--/]`, `[]-a]`, `[[-a]` and `[\x5d-a]` among them; its errors, and
that it takes `\ud800`, `\x110000`, `\cA`, `[[.a.]]` and `[[=a=]]`,
which the crate refuses; and, under `pg_c_utf8` with the flag `i`,
`[Ā-ſ]` matching `I`, `i` and `S` and not `s`, and `[ǅ-ǅ]` matching `ǅ`
where `[ǅ]` does not. PostgreSQL 19 and 18 were not asked; the corpus
asks them.

## Decisions of the maintainer

- 2026-12-03: the entry `regexp-brackets-and-escapes`, asked for with
  `regexp-class-escapes`, its uses the removal of the characters beyond
  ASCII by `[^\x00-\x7F]` and a word of Cyrillic letters by `[а-яё]+`.
- 2026-12-25: ranges without regard to case as decision 3 says, by rows
  up to today's bound of 4 128; long ranges with `i` stay with the core.
- 2026-12-25: collating elements and equivalence classes,
  `[[.hyphen.]]` and `[[=a=]]`, stay with the core.
- 2026-12-29: the plan approved, with decision 4: no new limit for the
  slow compiling of large sets past U+FFFF, its patterns pinned in the
  gate, the gap noted in the roadmap's "Not placed". Refused with it: to
  weigh sequences of four bytes more in the measure and to measure every
  pattern with such a set, which would close the gap, need a new
  calibration of the gate, and refuse some patterns taken today.

## Files

- `crates/pg-regex/src/parse.rs`: the escapes, the members, the ranges.
- `crates/pg-regex/src/lib.rs`: the walk of a range's rows in `Cases`;
  the documentation of the forms, in `Regex::new`,
  `Regex::with_options`, `Options::case_insensitive` and `Cases`, which
  says today that the pattern's characters and ASCII are rows enough.
- `crates/pg-regex/src/tests.rs`, `crates/pg-regex/src/properties.rs`,
  `crates/pg-regex/tests/corpus.rs`,
  `crates/pg-regex/fuzz/fuzz_targets/pattern.rs`: the tests, and the
  rows they build.
- `tools/pg-regex-check/src/forms.rs`, `corpus.rs`, `hand.rs`,
  `cases.rs`, `compare.rs`: the recognizer, the worlds, the list, the
  tables of cases, the comparison.
- `crates/pg-regex/tests/corpus/brackets.txt`: the world of brackets.
- `kernels/regexp.c`: `regex_cases`.
- `test/greengage/sql/regexp.sql`: PostgreSQL 12.

## Tests

The specs name them, scenario by scenario.
