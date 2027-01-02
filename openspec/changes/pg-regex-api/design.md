# Design

## Context

`pg-regex` compiles a pattern into a `Regex`, or gives a `Refusal`. A
`Regex` answers a batch of strings into slots the caller gives, within a
budget of steps, and takes no memory. A `Replacement` measures and
writes the replaced strings from those answers. An answer has three
states: a match with its groups, no match, and a string **given up**,
which the crate leaves to PostgreSQL. A string is given up, for
instance, where a bound of a word would have to look at a byte past
ASCII.

The crate has one caller in production, `regex.rs` of `tessera-capi`. It
keeps 64 slots beside the compiled pattern, fills them by `find_batch`,
packs the answers it keeps, and measures and writes the replacements
from them. Its loops over rows are fast because the slots are plain
values that the search clears and fills in place. No change here may
make them slower.

The crate is not published, so nothing outside this repository holds to
its API. After the change `pg-regex-repository` moves the crate and
publishes 0.1.0, each break costs a new version of the crate and an
update of Tessera. So the breaks are made now, with the crate, its
caller, its tool and every check in one pull request.

Two reviewers read the API apart from each other, and the findings they
share and those checked against the code make this change.

Decisions of the maintainer:

- 2027-01-02: the seven changes of this design, made in Tessera before
  the move; the texts of the crate name no host project.

## Goals / Non-Goals

**Goals:**

- A caller cannot take a string given up for one without a match, nor a
  string not answered where it reads what a call returned or slots it
  made for the call.
- A caller can tell a fact it did not give, which it can cure, from
  every other refusal without reading a text.
- One way to do a thing, and a short way for the collation `C`.
- The documentation promises only what later versions will keep.
- The same machine code in the loops over strings and rows.

**Non-Goals:**

- No other pattern is taken, no answer changes.
- No change of Tessera's C API or of its SQL behavior.
- No helper that allocates, such as a searcher of one string that owns
  its scratch area. It can be added later without a break.
- No type for a position in characters. A name says it, see below.

## Decisions

### An answer is a type of its own

Was: `Captures` stood for all three states. `matched()` told them apart,
and `get()` read without asking.

Will be:

```
Answer ── captures() ──► Err(CallError::GaveUp)   given up
                         Ok(None)                 no match
                         Ok(Some(&Captures)) ───► get(0), get(1), …
```

```rust
impl Answer {
    pub const fn captures(&self) -> Result<Option<&Captures>, CallError>;
}
impl Default for Answer          // given up: to make the slots
impl From<Option<Captures>> for Answer
impl Captures {
    pub fn get(&self, index: usize) -> Option<Range<usize>>;
}
```

`Answer` is a struct of one private field, the `Captures` of today. So
its size and its bytes stay, as does the search that fills it, and the
state given up stays in the first span. It is `Copy`, as a caller moves
the answers it keeps to the front of its slots. `Captures` is given only
inside `Some`, so it is always a match, and it has no `Default`. Its
`get(0)` is always `Some`. The debug assertion in `get` leaves: no state
is left for it to guard.

`Answer::default()` reads as given up. It makes the slots before a call,
and a slot no call has answered is exactly a string the caller must
still leave to PostgreSQL. Today a fresh slot reads as no match, which
is a wrong answer. Refused: a fourth state, "not answered". The caller
would do the same for it as for a string given up.

`From<Option<Captures>>` serves a caller that finds a match by
`matches`, one after another, and replaces it by `length` and `write`,
as Tessera does for the `N`th match.

Refused: `Result<Option<Captures>, CallError>` as the slot itself. The
standard library's type needs no name of ours, but its tags lie outside
of the spans, so each slot grows, and the search would write a slot by
another way. Refused too: `get` that returns an error. Every read of a
group would check what one read of the answer has settled.

### `find` gives an option

Was: `find(..) -> Result<Captures, CallError>`, and then `matched()?`,
which cannot fail there. Will be: `Result<Option<Captures>, CallError>`.

### A batch returns the slots it answered

Was: a count. Will be: the slice of the answered slots, from the first.

```rust
pub fn find_batch<'a>(
    &self,
    haystacks: &[&[u8]],
    scratch: &mut [u64],
    answers: &'a mut [Answer],
    budget: &mut u64,
) -> Result<&'a [Answer], CallError>;
```

`find_batch_from` takes `start_chars` after the strings and returns the
same. A loop over what the call returned reads finished answers alone.
Its length says how many. The slots stay the caller's: when the returned
slice is no longer used, Tessera packs them in place as before, from
`…?.len()`.

A caller can still drop the slice and read its own array. Where the
budget ran out inside the division of a match, the slot of that string
holds the bounds of the match and some of its groups. The call now
writes "given up" there before it returns, once a call and outside of
the loop. Slots after it keep what they held: fresh ones read as given
up, and reused ones hold the answers of another batch, as the
documentation says.

`Replacement::length` keeps its pair, the bytes and the count of strings
measured. It writes no slot, so a caller cannot read one too many.

Refused: clearing every slot past the last answered one, a pass over
530 bytes a string for slots no caller should read.

### A missing fact is a kind of refusal

Was: `RefusalKind::Form` for a form not taken and for a fact not given.

Will be:

| Kind | Met | The caller may |
|---|---|---|
| `Form` | a form not taken, or PostgreSQL's error | ask PostgreSQL |
| `Limit` | a limit of the crate | ask PostgreSQL |
| `MissingCases` | a character `Cases` lack | give its row, try again |
| `MissingClass(class)` | a class not given | give it, try again |

`MissingClass(Class::Alnum)` also stands where `alnum` was given over
ASCII alone and the pattern reads it past ASCII, as `\w` does. Without
regard to case `upper` and `lower` read `alpha`, so the class named is
the one to give, `Alpha`. A bound of a word by an `alnum` whose
characters of ASCII are not the letters and the digits stays `Form`: to
give more characters does not cure it.

The refusal is the first met reading the pattern, as before. So a
pattern with two missing facts names one at a time, and a pattern
refused for a fact may still hold a form not taken. The documentation
says so. Classes are read in two places of the parser, the reading of a
class and the test of a bound's `alnum`, and cases in two, a character
and a range; each gives its kind.

Checks that compare a kind with `Form` to mean "not past a limit" would
pass over the new kinds without a word: three do, in the comparison tool
and in the fuzz target. They ask for `Limit` instead, or name the kind
they expect. The fuzz target still reads one text, of a bound refused
for an `alnum` of other characters, which is a `Form` among others.

`Class` gains `Hash`, which `RefusalKind` has. Places and texts stay.

Refused: a kind apart for PostgreSQL's own errors. The crate does not
know them all: it stops at the first reason, and PostgreSQL has a
measure of complexity the crate does not follow.

### One constructor for each reading

`Regex::new` reads with the groups, `Regex::with_options` reads as the
options say. `new_without_groups` leaves with its documentation, which
moves to `Options::without_groups`. The crate's tests and the tool call
`with_options`.

`Classes::with_ascii(class, ranges)` becomes
`Classes::with_alnum_over_ascii(ranges)`. Only the bounds of a word read
a class over ASCII alone, and they read `alnum`. Given so, any other
class did nothing but refuse the pattern.

### The facts of `C`

```rust
impl Cases<'static>   { pub const fn c() -> Self; }
impl Classes<'static> { pub const fn c() -> Self; }
```

Where the character type of a collation is `C`, as for `C` and `POSIX`
but not for `C.UTF-8` or `pg_c_utf8`, PostgreSQL maps and tests ASCII
alone. Every other character is its own lower and upper case, and in
none of the nine classes a collation gives. `Classes::c` gives the nine,
whole, as constant ranges. `Cases::c` cannot list a row for each
character of Unicode. It holds the 128 rows of ASCII and a mark that a
character without a row is its own case:

- for one character without a row, as `é`, the lookup gives the
  character itself, twice, and the pattern keeps it as it is written;
- for a range, the lookup gives the rows that lie within it, none for
  `[а-я]`. The parser adds the cases of these rows that lie outside the
  range, as PostgreSQL does: `[Z-é]`, which holds `a` to `z`, gets `A`
  to `Y`. No range gets more than 52 characters.

Rows a caller gives by `Cases::new` stay strict: a character without a
row refuses the pattern.

The model that judges the crate shares its parser, so it cannot judge
these lookups. PostgreSQL's answers do. Under `C` the comparison tool,
which asks a running server, and the corpus's list written by hand
compile by the ready facts. The list gains ranges across the end of
ASCII, as `[z-\x80]`, and the corpus already keeps PostgreSQL's answers
for a range of Armenian letters without regard to case. The tables
themselves are compared with the rows and the classes the corpus keeps
for `C`. The fuzz target compiles by them too, beside a table that lacks
characters.

They are no default: under another collation they give wrong answers,
and only the caller knows its collation.

### `write` without a length

Was: `write(.., length, buffer, ..)` compared `buffer` with `length`
before the first byte, and then checked each piece against the buffer.

Will be: `write(.., buffer, ..)` checks each piece against the buffer.
What the parameter gave is a promise that a buffer too short stays
untouched, for a caller that passes the right length. A caller that has
the length makes this comparison in a line. Tessera's two entry points
take the length from C, and make it themselves, so the C API promises
what it did. The bound of the work already reads the buffer's length,
not the parameter.

The crate then promises less: a write into a buffer too short fails, and
may have written the strings before and a part of its own. It never
writes past the buffer. It does its steps up to the piece that does not
fit, so the error is `BufferTooSmall`, or `BudgetSpent` where the budget
ends first, as it is today for a length too small. The write that checks
nothing, as its budget covers it, fails at the same piece with the same
error.

### The name of a start

The parameter is `start_chars`. Every other place in the API is a byte.
Refused: a type `CharIndex`, which the compiler would check. It is a
twelfth type, and a caller that has an integer would wrap it without a
thought.

### What a later version may change

The crate's page gets a section that says what a caller must not rely
on. Forms the crate refuses today are planned, and some of today's
promises would make taking them a break:

- **A group may take no part in a match.** `get` of a group is then
  `None`. Today every group of a pattern taken has a piece; `(a)?`, when
  it is taken, will not always.
- **The steps of a call.** What is a step and a unit is documented for
  each version. The number for a pattern and a string may change. What
  stays: a call does at most its budget and one unit, and a budget of at
  least the call's work finishes every string, those given up among
  them. A string past a budget of its own is given up whatever the
  call's.
- **The place and the text of a refusal.** When a form is taken, a
  pattern refused at it may be refused further on.
- **A refused pattern may be taken.** Already said.
- **Which strings past ASCII are given up.** Already said. A string of
  ASCII alone is never given up for its bytes.

Two sentences are corrected. A string that did not finish needs a budget
of its own steps to be sure to finish, not "only" such a budget. The
example of `find_batch` no longer shows that an address takes 53 steps.

### The texts name no host

Comments, tests, the spec, the design and the tool say "a caller" or "a
database's backend". The crate's address in `Cargo.toml` changes with
the move. The contract's rule "Free of Tessera and of PostgreSQL" keeps
its words, as a rule changes only in a pull request of contracts alone.

## Measurement plan

The loops that matter are the walks of the automata, the search of a
batch, the division of a match, and the measuring and the writing of
replacements, as built into the library Tessera installs.

1. The machine code of a release build, base against change:
   `tessera-bench --base REF --disasm --module kernels`. Every loop over
   bytes must be the same but for registers and places. A loop over
   strings or rows may not be longer without a reason written down. New
   calls of `memcpy`, new branches a row and new copies of a function
   put in line are looked for too, above all in the search of a pattern
   tied to the start, the `N`th match and the replacement.
2. The family `regexp` of `bench/pg`, when the first step shows a loop
   over strings, rows or bytes, or the calls it makes, changed: `cargo
   ab measure --base REF --family regexp --counters --cycles --rounds 2
   --deadline 300`, and its instructions by a run without `--cycles`. No
   case may take over 1 % more cycles beyond the control's move, as
   confirmed by a second run. The run waits for an idle machine.

If the first step shows no such change, the second is not run, and the
pull request says so.

## Risks / Trade-offs

- The type `Answer` might make the compiler copy an answer of 530 bytes
  where it wrote one in place → the first step of the plan looks for new
  calls of `memcpy`.
- A test that compiled by a shorter name now builds options: longer
  lines in tests → a helper in the tests' support, where there are many.
- A user may take `Cases::c()` for a good default → its documentation
  opens with "for the collation `C` alone" and shows `é`.
- The plan of `pg-regex-repository` lists "another place of a refusal"
  and "a string given up now" as breaks, against this design → it is
  edited before the move.
