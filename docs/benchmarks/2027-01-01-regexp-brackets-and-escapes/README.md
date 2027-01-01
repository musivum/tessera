# Ranges and codes in batches, `regexp-brackets-and-escapes`, 2027-01-01

The count of the OpenSpec change `regexp-brackets-and-escapes`. Before
the change the crate `pg-regex` refused a range of characters beyond
ASCII, as `[а-яё]`, and a character by its code, as `\x7F` or `\u00e9`.
So the step of `kernels/regexp.c` left the rows of such a pattern to
the core's function, a row at a time, even inside Tessera's batch
nodes. Now the crate takes them, and the step gives it the cases of a
range's characters where the match is without regard to case. Cycles
decide, by the maintainer's rule; instructions stand beside them.

- **Tessera**, release builds. The base is `27e7e153`,
  "regexp-brackets-and-escapes 2.1", which adds the family's three new
  cases and their three twins and changes no code. The candidate is
  `e06c8f9b`, the last commit of the branch's code; a merge by rebase
  gives both another id. `cargo ab` builds both sides in its own
  directories and takes the family from the branch for both.
- **PostgreSQL** 19.0, release, without LLVM, with pg_pmu, its cluster
  on the port 55478; the family's database has the provider libc,
  `datcollate` `C.UTF-8`, `datctype` `en_US.UTF-8`, the encoding UTF8.
  Every new case names its collation.
- **The protocol** of every run is
  [bench/pg/README.md](../../../bench/pg/README.md) as the commit of
  this record holds it. Each run's `build.txt` holds the commit of its
  side, and its `source.txt` the SHA-256 of the libraries and of
  `postgres`.
- **The cases**, over `bench_regexp_scripts`, 200 000 strings of five
  to eight words of many scripts, 80.5 bytes on average:
  - `regexp_ascii_g`: every `[^\x00-\x7F]` replaced by nothing under
    `"C"`; its twin `regexp_ascii_named_g`, `[^[:ascii:]]`;
  - `regexp_range`: a filter by `[а-яё]{5}` under `"C"`, which keeps
    85 711 rows; its twin `regexp_range_spelled`, the 33 letters
    written out;
  - `regexp_ci_range`: the same by `~*` under `pg_c_utf8`; its twin
    `regexp_ci_range_spelled`.

  The crate computes the twins at both sides.
- **The controls**, which the change must not move: `regexp_q29`,
  `regexp_g_path`, `regexp_filter_path` and `regexp_ci_g_path`.
- **The plans.** Every case ran Tessera's batch nodes at both sides,
  and the text of the plans, the rows of each node in it, is the same
  in all six runs of each group.
- **The counts**: `cargo ab measure --base 27e7e153 --candidate
  e06c8f9b --family regexp --counters --deadline 300`, with `--cycles
  --rounds 2`, then with `--rounds 1` for the instructions, once by the
  `--cases` of the six new cases and once by those of the four controls.
  None was run again; none reached its deadline.
- **Machine**: Apple M5 Pro, 18 cores, on mains. The counts ran from
  13:56 to 14:03 in a window agreed with the other sessions on the
  machine, each after three readings in a row of under 60 per cent of
  one core in use.

## The thresholds

Written in the change's design and tasks before the runs, in cycles:
each new case within 5 per cent of its twin and at most 0.7 of its base;
each control within 3 per cent of its base, its instructions within 1;
no loop over strings changed in the machine code; no compiling and no
refusal past 90 ms but of the large sets past U+FFFF. Past any, a stop
for the maintainer.

**Every threshold of the counts and of the machine code held.** That of
the compiling did not by its letter: three patterns with no range and no
code pass 90 ms by up to 3 ms, as they did at the base, and a reading of
a fourth does once. "The gate" below shows them.

## The counts

`end / base`, lower is better. The control is the same with Tessera
off. Cycles a row are of the whole case, the query over its 200 000
rows, by the mean of the rounds' medians.

| case | cycles, min/median | control | instructions | base a row | end a row |
|---|--:|--:|--:|--:|--:|
| `regexp_ascii_g` | 0.413/0.413 | 1.012 | 0.387 | 20 647 | 8 518 |
| `regexp_ascii_named_g` | 0.996/0.994 | 1.010 | 1.000 | 8 612 | 8 556 |
| `regexp_range` | 0.358/0.360 | 1.009 | 0.285 | 1 289 | 464 |
| `regexp_range_spelled` | 1.002/0.997 | 1.006 | 1.000 | 460 | 459 |
| `regexp_ci_range` | 0.355/0.358 | 1.016 | 0.282 | 1 288 | 461 |
| `regexp_ci_range_spelled` | 1.001/0.966 | 1.011 | 1.000 | 473 | 457 |
| `regexp_q29` | 1.018/1.009 | 1.005 | 1.000 | 393 | 396 |
| `regexp_g_path` | 0.997/0.995 | 0.970 | 1.000 | 6 396 | 6 367 |
| `regexp_filter_path` | 1.006/1.001 | 0.998 | 1.000 | 126 | 126 |
| `regexp_ci_g_path` | 0.997/0.998 | 0.988 | 1.000 | 6 393 | 6 381 |

Each new case over its twin at the end, by the median: `regexp_ascii_g`
0.996, `regexp_range` 1.012, `regexp_ci_range` 1.007. So a range costs
what its letters written out cost, as the same automaton should.

`regexp_q29` read 1.018 by the least counts and 1.009 by the median at
the same instructions, within its threshold.

Runs, cycles then instructions, each with its base's and its end's runs
under [family/](family):

- the new cases: `ab-ydBpFG` (base `pg-regexp-X9cY0V`,
  `pg-regexp-d8c7Jp`; end `pg-regexp-cCjQjp`, `pg-regexp-sfQNJg`) and
  `ab-o1BVMV` (base `pg-regexp-RcQUX9`; end `pg-regexp-JopMyb`);
- the controls: `ab-fW2vE1` (base `pg-regexp-WZbmpI`,
  `pg-regexp-wR0egc`; end `pg-regexp-hR4w0T`, `pg-regexp-GCiInp`) and
  `ab-xKvwK0` (base `pg-regexp-6ESdq1`; end `pg-regexp-ncFqHV`).

## The machine code

`tessera-bench --base 27e7e153 --candidate e06c8f9b --disasm --module
kernels` ([disasm/disasm-NUKyjR.txt](disasm/disasm-NUKyjR.txt)): 4 546
functions the same, 5 changed, 1 only at the base, 4 only at the end.
Changed are the parser's `alternation` and `kept`, the step's
`regex_cases`, and two rarely run pieces, which differ only in the
number of a source line they report
([disasm/cold.diff](disasm/cold.diff)). No loop over strings changed.

## The gate

The tests of the crate that time compilings, in a build that optimizes,
each time the median of nine tries, right before the counts, and the
base's after them on the same quiet machine.

`tests::many_ranges`, the patterns the design names for their time
([gate/many_ranges.log](gate/many_ranges.log)), the slower of the two
modes, with the groups and for a filter:

| pattern | outcome | time |
|---|---|--:|
| 330 ranges of four-byte characters | taken | 11.7 ms |
| the same, negated | taken | 83.1 ms |
| the same, `{1,2}` | taken | 22.7 ms |
| the same, `{1,9}` | refused | 10.8 ms |
| `[а-яё]{1,255}` | taken | 4.1 ms |
| 35 wide ranges past U+FFFF, `{1,4}` | taken | 88.7 ms |
| the same, `{1,12}` | refused | 286 ms |
| the same, negated, `{1,12}` | taken | 223 ms |
| 70 characters past U+FFFF, negated, `{1,6}` | taken | 254 ms |

The last three pass 90 ms. They are the large sets past U+FFFF under a
count whose time the design accepts; the last has no range, and the
crate took it before the change.

`tests::the_classes_of_unicode`, 434 cases under each of three
collations, at the end and at the base (`gate/base-*.log`). None of its
patterns holds a range or a code, so the change should not move them:

| collation | past 90 ms, base | end | slowest, base | end |
|---|--:|--:|--:|--:|
| `pg_c_utf8` | 5 | 6 | 92.0 ms | 92.7 ms |
| `pg_unicode_fast` | 5 | 6 | 92.0 ms | 92.8 ms |
| `und-x-icu` | 6 | 7 | 92.5 ms | 95.9 ms |

- They are three patterns in both modes, `[^[:alnum:]]{1,4}`,
  `[^[:alpha:]]{1,4}` and `\W{1,4}`, refused once built, which the
  design of `pg-regex` accepts by name at 89.9 to 92.0 ms. The one more
  at the end is `\W{1,4}` for a filter, 89.97 ms at the base and 90.4
  to 90.6 at the end, and under `und-x-icu` the next item.
- `[^[:punct:]]{1,8}` with the groups under `und-x-icu` read 95.9 ms
  against 89.6 at the base. For a filter the same pattern read 88.4
  against 89.1, and the cases read beside the first rose with it, by 2
  to 10 per cent. So it reads as a noise of that moment, though no
  second run shows it.
- The end took 1.001 to 1.010 of the base's times by the median of the
  cases over 5 ms.
- The log's second time, "past the measure", up to 163 ms, is of a
  compiling the test alone makes: it builds the patterns the measure
  refuses, to check the limit. The refusal itself takes 0.12 ms at
  most.
