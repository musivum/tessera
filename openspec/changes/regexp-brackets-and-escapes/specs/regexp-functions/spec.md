## ADDED Requirements

### Requirement: Ranges and codes of characters in batches
The calls this capability computes in batches, the filters,
`regexp_match` and its subscript, `substring` and `regexp_replace` with
and without flags, a start and a count, whose pattern is not a column
and holds a range of any two characters, an escape of one character in a
bracket expression, or a character written by its code, as the
requirement "Any character in a bracket expression and by its code" of
pg-regex lists them, SHALL be computed by Tessera's expressions a batch
at a time under every deterministic collation, and SHALL give for every
row whose string is valid UTF-8 with no zero byte the core's result for
the call, its flags and its collation. Without regard to case the core's
function MAY compute, a row at a time, the rows of a pattern that writes
a character beyond ASCII by its code, and of one whose characters, those
between the ends of its ranges beyond ASCII and the 128 of ASCII
together, each counted once, are more than `TESS_REGEX_CASES_MAX`,
4 128. The other rows the core's function computes, the errors raised
and where, and a collation that is not deterministic SHALL be as the
requirement "regexp_replace in batches" states.

#### Scenario: Filters, matches and replacements with ranges and codes
- **WHEN** queries over a `text` column, read in the bytes form and as
  `Datum` values, holding words of several scripts, URLs, brackets and
  backslashes, tabs and newlines, `NULL` rows and empty strings, over
  several batches, filter by `~`, `!~` and `regexp_like`, and compute
  `regexp_match` and its subscript, `substring` and `regexp_replace`
  with `g`, a start and a count, by `[^\x00-\x7F]`, `[а-яё]+`,
  `([À-ÿ])([a-z]*)`, `[^ -~]`, `[\[\]\\]`, `[\n\t]+` and `\u043f`,
  under the collations `"C"`, `pg_c_utf8` and `"und-x-icu"`
- **THEN** their results are those of the core
- **Verified by:**
  `test/sql/types.sql::-- spec: regexp-functions/Filters, matches
  and replacements with ranges and codes`;
  `test/sql/source_scan.sql::-- spec: regexp-functions/Filters, matches
  and replacements with ranges and codes`

#### Scenario: Ranges and codes without regard to case
- **WHEN** the same queries compute by `~*`, `!~*` and the flag `i` with
  `[а-яё]+`, `[а-\я]+`, `[\u0430-\u044F]+`, `[Ā-ſ]`, `\u00e9` and
  `[一-鿿]`, under those collations, the database's default and a Turkish
  collation of libc that the suite makes where the machine has one
- **THEN** their results are those of the core
- **Verified by:**
  `test/sql/types.sql::-- spec: regexp-functions/Ranges and codes
  without regard to case`;
  `test/sql/source_scan.sql::-- spec: regexp-functions/Ranges and codes
  without regard to case`

#### Scenario: The rows the crate computes with ranges and codes
- **WHEN** the kernels' test module calls the step of each function over
  its column of 200 rows built in C, under `"C"` and `pg_c_utf8`: with
  regard to case by `[^\x00-\x7F]`, `[а-яё]+`, `[一-鿿]` and
  `[\u0430-\u044F]`; and without it by `[^\x00-\x7F]`, `[а-яё]+`,
  `[а-\я]`, the range `[Ѐ-ӿ]` written twenty times in one bracket, a
  range across the surrogates, the range U+0080 to U+101F, whose 4 000
  characters fill the table, the range longer by one character,
  `[一-鿿]` and `\u00e9`; and compares each row of the tables of cases
  with the core's cases
- **THEN** every row equals the core's; the crate computes the rows of
  every pattern with regard to case, and without it of every one up to
  the range that fills the table; the core's function computes the rows
  of the last three, whose table holds the pattern's own characters and
  ASCII alone
- **Verified by:**
  `test/sql/kernels_module.sql::-- spec: regexp-functions/The rows the
  crate computes with ranges and codes`

#### Scenario: The core's errors of a range and a code
- **WHEN** a query computes `regexp_replace` and filters by `~` with
  `[z-a]`, `[я-а]`, `\x`, `\u00e` and `[a-\d]` that a subquery gives,
  once over rows and once over a table with no row
- **THEN** the first raises the core's errors and SQLSTATE at the first
  row evaluated, and the second raises none
- **Verified by:**
  `test/sql/types.sql::-- spec: regexp-functions/The core's errors
  of a range and a code`;
  `test/sql/source_scan.sql::-- spec: regexp-functions/The core's errors
  of a range and a code`
