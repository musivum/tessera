## ADDED Requirements

### Requirement: Any character in a bracket expression and by its code
The crate SHALL take, by every way to compile a pattern, a range of any
two characters in order, every escape of one character as a member of a
bracket expression and as an end of a range, a `[` as a plain member,
and a character written by its code, as
[`Regex::new`](../../../crates/pg-regex/src/lib.rs) lists them. Every
call over strings of such a pattern SHALL give PostgreSQL's answers, on
the terms the call states. A code that is no Unicode scalar value SHALL
be refused.

#### Scenario: Every bracket expression of a small world
- **WHEN** `[`, one to four of the tokens `a`, `z`, `-`, `]`, `[`, `^`,
  `\]`, `\-`, `\\`, `\x5D`, `é`, `\u044F` and `\d`, and `]` are compiled
  as a pattern, every sequence of them, by the classes of `C`, and
  matched against each of a list of strings: single characters, the ends
  of the ranges, their neighbours and the characters `\x5D` with the `a`
  after it means among them, and pairs of `a`, `z` and `-`
- **THEN** each pattern PostgreSQL rejects is refused, each one that a
  recognizer of the forms, written apart from the crate's parser, calls
  a form is taken, and no other, and each one taken matches the
  strings PostgreSQL says, read from its corpus of answers
- **Verified by:**
  `crates/pg-regex/tests/corpus.rs::the_world_of_brackets`;
  `.github/workflows/ci.yml::diff -ru crates/pg-regex/tests/corpus`

#### Scenario: Ranges and codes by hand, and past the corpus
- **WHEN** a list written by hand is matched: `[^\x00-\x7F]` with every
  match replaced by nothing, `[а-яё]+`, `[À-ÿ]`, `[A-z]`, `[^ -~]`,
  `[\[\]]`, `[a\-z]`, `[\n\t ]`, `[+--]`, `[--/]`, `[]-a]`, `[[(]`,
  `[\x00-\U0010FFFF]`, `[\b]`, `\x41`, `\x41b`, `\u0041b`, `\u00e9`,
  `\0`, `\012`, `\a`, `\B`, `\e`, `\f`, `\v`, `\U0001F600`, `\é` and
  `\bword\b`; and patterns with
  ranges beyond ASCII and escapes, drawn past the corpus, are matched by
  the crate and by a running PostgreSQL of each supported release
- **THEN** the answers are PostgreSQL's: `\x41b` matches the one
  character U+041B, `\u0041b` matches `Ab`, and `\bword\b` matches `word`
  between two backspaces and not between two spaces
- **Verified by:**
  `crates/pg-regex/tests/corpus.rs::the_list_written_by_hand`;
  `.github/workflows/ci.yml::diff -ru crates/pg-regex/tests/corpus`;
  `.github/workflows/ci.yml::-p pg-regex-check -- compare`

#### Scenario: Ranges without regard to case
- **WHEN** `[ǅ-ǅ]`, `[à-þ]` and `[Ā-ſ]` are compiled without regard to
  case, both ways, by the cases the core gives under `C`, `pg_c_utf8`
  and `und-x-icu`, and matched against the letters of the worlds of
  case; `[^\x00-\x7F]` and `[^[:ascii:]]` by a table that gives `i` the
  upper case `İ`; and `[а-я]` by a table that lacks `б`
- **THEN** the answers of the first are PostgreSQL's, read from its
  corpus; `[^[:ascii:]]` matches `İ` and `[^\x00-\x7F]` does not; and
  the last pattern is refused as a form, where its range begins
- **Verified by:**
  `crates/pg-regex/tests/corpus.rs::the_worlds_of_case`;
  `crates/pg-regex/src/tests.rs::one_set_one_parsed_pattern`;
  `crates/pg-regex/src/tests.rs::folded_ranges_beyond_ascii`;
  `crates/pg-regex/src/tests.rs::a_character_the_rows_lack`;
  `.github/workflows/ci.yml::diff -ru crates/pg-regex/tests/corpus`

#### Scenario: Codes and members refused
- **WHEN** `\x`, `\xg`, `\u00e`, `\U0010FFF`, `\ud800`, `\x110000`,
  `\x100000041`, `\cA`, `\1`, `\101`, `[\1]`, `[\A]`, `[z-a]`,
  `[\x7F-\x00]`, `[a-c-e]`, `[a-[:digit:]]`, `[a-[.z.]]` and `[[.a.]]`
  are compiled
- **THEN** each is refused as a form, at the byte
  [`Regex::new`](../../../crates/pg-regex/src/lib.rs) names
- **Verified by:**
  `crates/pg-regex/src/tests.rs::forms_refused`

#### Scenario: As the model, at the limits, no memory, no panic
- **WHEN** patterns with ranges beyond ASCII and escapes, drawn at
  random, are compiled both ways, with regard to case and without it,
  and matched against strings drawn at random; the range of all
  characters written 330 times, a range of 4 000 characters written 330
  times by a table of 4 128 cases, 330 ranges of characters of four
  bytes, alone and under a count, and 35 wide ranges of them under
  counts, are compiled; such patterns match and replace batches of
  strings in a build that counts allocations; and a fuzz target compiles
  arbitrary strings
- **THEN** the answers are what the reference apart from the engine
  says; each of the long patterns is taken, or refused as past a limit,
  as its pin says; no call allocates and none panics
- **Verified by:**
  `crates/pg-regex/src/properties.rs::the_crate_answers_as_the_model`;
  `crates/pg-regex/src/properties.rs::case_as_the_model_with_groups`;
  `crates/pg-regex/src/properties.rs::case_as_the_model_without_groups`;
  `crates/pg-regex/src/tests.rs::many_ranges`;
  `crates/pg-regex/tests/alloc.rs::a_call_takes_no_memory`;
  `crates/pg-regex/tests/alloc.rs::every_match_takes_no_memory`;
  `crates/pg-regex/fuzz/fuzz_targets/pattern.rs::fuzz_target!`

## MODIFIED Requirements

### Requirement: Patterns compiled without regard to case
The crate SHALL compile a pattern without regard to case, with its
groups, and without them for a test of a match as for `~*`, by
`Regex::with_options` and a table of the lower and upper case of
characters that its caller gives, `Cases`, whose documentation, at
[`Regex::with_options`](../../../crates/pg-regex/src/lib.rs), holds the
rules of the reading, its forms and its limits; it SHALL refuse a
pattern that needs the cases of a character the table lacks, and run
no code of its caller while it compiles. Every call over strings of a
pattern so compiled SHALL give the answers PostgreSQL gives for the
pattern with the flag `i` added to those the call's requirement names,
under a deterministic collation whose lower and upper case of each
character the pattern folds are those the caller gave, on the terms
the call states; a pattern compiled so without its groups SHALL answer
as the requirement "Patterns compiled for a test of a match" states,
with `i`.

#### Scenario: Case over small worlds
- **WHEN** every pattern of a world of case, of one piece of `a`, `A`,
  `é`, `ſ`, the Kelvin sign, `ǅ`, `σ`, `ς`, `.`, a range of letters, a
  single member `[ǅ]` and a bracket expression with `^`, and of two
  pieces of `a`, `ſ` and `ǅ`, with a group that captures or none, with
  both anchors and without, is compiled without regard to case, with
  its groups and without them, by the cases the core gives under each
  of the collations `C`, `pg_c_utf8` and `und-x-icu`, and matched
  against the empty string, each of twenty-three letters and their cases,
  and the pairs of six of them, also for every match replaced by
  `[\&]`
- **THEN** the match, the bounds of every group and the strings
  replaced are those PostgreSQL gives with the flag `i` under that
  collation, read from its corpus of answers
- **Verified by:**
  `crates/pg-regex/tests/corpus.rs::the_worlds_of_case`;
  `.github/workflows/ci.yml::diff -ru crates/pg-regex/tests/corpus`

#### Scenario: Case written by hand, and past the corpus
- **WHEN** a list written by hand is matched without regard to case
  under those collations: Q29's pattern in capitals over addresses of
  both cases, `google` against words of mixed case, the ranges `[a-f]`
  and `[A-F]`, `[^a]` against `A`, `k` and the Kelvin sign, `s` and
  `ſ`, `i`, `I`, `ı` and `İ`, `é` and `É`, `ǅ`, `σ`, `ς` and `Σ`, and
  the written range `[ǅ-ǅ]`; and patterns drawn past the corpus are
  matched against strings with capitals and those letters by the crate
  and by a running PostgreSQL of each supported release, under `C` and,
  where the machine has them, ICU's and libc's collations for a
  language, a Turkish one among them
- **THEN** the answers are PostgreSQL's under each collation: `[ǅ-ǅ]`
  matches `ǅ` under all three, and `[ǅ]` under `C` alone
- **Verified by:**
  `crates/pg-regex/tests/corpus.rs::the_list_written_by_hand`;
  `.github/workflows/ci.yml::diff -ru crates/pg-regex/tests/corpus`;
  `.github/workflows/ci.yml::-p pg-regex-check -- compare`;
  `.github/workflows/nightly.yml::--icu-locale en-US`;
  `.github/workflows/nightly.yml::--libc-locale tr_TR.UTF-8`

#### Scenario: Case as the model
- **WHEN** patterns of the forms, drawn at random past the small world,
  are compiled without regard to case, both ways, by tables drawn from
  those of `C`, of Unicode's simple mappings and of a Turkish `i`, and
  matched, for the first match and for every match, against strings
  drawn with capitals, ASCII and multibyte UTF-8
- **THEN** the answers are what the reference apart from the engine
  says for the same patterns
- **Verified by:**
  `crates/pg-regex/src/properties.rs::case_as_the_model_with_groups`;
  `crates/pg-regex/src/properties.rs::case_as_the_model_without_groups`

#### Scenario: Cases not given, no memory, no panic
- **WHEN** a table of cases is made of rows out of order; a pattern is
  compiled without regard to case by a table that lacks one of its
  characters; patterns compiled without
  regard to case match and replace batches of strings in a build that
  counts allocations; and a fuzz target compiles arbitrary strings
  without regard to case, both ways, and matches the ones taken against
  arbitrary bytes
- **THEN** the table is refused, and the pattern; no call allocates,
  none panics, and every bound lies within the string
- **Verified by:** `crates/pg-regex/src/tests.rs::cases_ascending`;
  `crates/pg-regex/src/tests.rs::a_character_the_rows_lack`;
  `crates/pg-regex/tests/alloc.rs::a_call_takes_no_memory`;
  `crates/pg-regex/tests/alloc.rs::every_match_takes_no_memory`;
  `.github/workflows/ci.yml::-p pg-regex --test alloc`;
  `crates/pg-regex/fuzz/fuzz_targets/pattern.rs::fuzz_target!`
