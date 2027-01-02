# A change of the crate's API, `pg-regex-api`, 2027-01-02

The count of the OpenSpec change `pg-regex-api`, which changes the
public API of the crate `pg-regex` and no answer: a string's answer is a
type of its own, a batch gives the slots it answered, and a write
compares no length. The machine code of the calls over strings changed,
so the family `regexp` was counted, to see that no case pays for it.

- **Tessera**, release builds of `cargo ab`. The counts of the end
  compare `f7c11488`, the end of the branch's code, with `450a04da`, the
  commit of `main` it stands on; a merge by rebase gives the branch's
  commits other ids. The counts before them had other revisions, which
  each report names at its top.
- **PostgreSQL** 19.0, release, without LLVM, with pg_pmu, the cluster
  of [bench/pg](../../../bench/pg/README.md) on the port 55478.
- **The cases** were chosen before the first count, one or two for each
  path the change touches: the first match replaced (`regexp_q29`,
  `regexp_host`, `regexp_word`, `regexp_word_absent`), every match
  (`regexp_g_digits`, `regexp_g_path`), a start and the `N`th match
  (`regexp_start`, `regexp_nth`), filters (`regexp_filter_path`,
  `regexp_filter_host`, `regexp_ci_filter_path`), matches in an output
  (`regexp_match_host`, `regexp_match_piece`), patterns that take turns
  (`regexp_turns`), classes and bounds (`regexp_class_digits`,
  `regexp_word_bound_scripts`).
- **The threshold**, of the change's design: no case over 1 per cent
  more cycles beyond the control's move, as a second run confirms.
- **Machine**: Apple M5 Pro, 18 cores, on mains, in windows agreed with
  the other sessions on the machine. A flagged case was counted again,
  as the threshold asks; every count made is kept here. None reached its
  deadline of five minutes.

## What the counts found

The first count, `ab-wYlb0v` and `ab-f530q2`, and its repeat,
`ab-LZlqLg`, showed `regexp_nth` at 1.021 and 1.018 of the base's
cycles, and at 1.012 of its instructions (`ab-i5TAcK`): some 50
instructions more a row. `Answer::from`, which makes an answer of a
match found, cleared an empty answer of 530 bytes for every string,
where the base cleared one only for a string without a match. With the
empty answer made only where it is needed, `regexp_nth` counts as the
base does. `regexp_host`, at 1.049
and 1.017 in the same runs with 1.001 of the instructions, went to 1.000
with the next build.

`regexp_start` was then flagged in three counts of three rounds
(`ab-2Psq1y`, `ab-Suid4E`, `ab-kqx9ng`), at 1.003 to 1.021 by the
median, with 1.002 of the instructions, while its control, the query
without Tessera, moved by itself from 0.973 to 1.011. So it was counted
again with six rounds of five readings, where the control stood still.
Both sides were also built with the functions and the loops of their
Rust code aligned to 64 bytes (`RUSTFLAGS='-C
llvm-args=-align-all-functions=6 -C llvm-args=-align-loops=64'`, and
`--copt=-falign-functions=64` for the C code), to tell the work from the
code's place.

## The end against the base

Ratios of the end to the base; lower is better. Cycles are of three
rounds of three readings a side, `ab-kqx9ng` and `ab-3BYTut`, by the
least count and by the median; the control is the median of the same
query with Tessera off. Instructions are of one round, by the median.

| case | cycles, min/median | control | instructions |
|---|--:|--:|--:|
| `regexp_q29` | 1.016/1.009 | 0.991 | 1.001 |
| `regexp_host` | 1.018/0.996 | 0.988 | 1.001 |
| `regexp_word` | 0.998/0.991 | 0.998 | 1.000 |
| `regexp_word_absent` | 0.997/0.992 | 0.992 | 1.000 |
| `regexp_g_digits` | 0.993/0.978 | 0.994 | 0.997 |
| `regexp_g_path` | 0.993/0.995 | 1.002 | 0.994 |
| `regexp_start` | 1.014/1.003 | 0.973 | 1.002 |
| `regexp_nth` | 1.006/0.983 | 0.997 | 0.998 |
| `regexp_filter_path` | 1.003/1.009 | 1.006 | 1.000 |
| `regexp_filter_host` | 0.992/1.008 | 1.003 | 1.000 |
| `regexp_ci_filter_path` | 1.007/1.015 | 0.992 | 1.000 |
| `regexp_match_host` | 0.996/0.998 | 0.999 | 1.000 |
| `regexp_match_piece` | 0.996/0.978 | 1.004 | 1.000 |
| `regexp_turns` | 1.011/1.005 | 0.999 | 1.001 |
| `regexp_class_digits` | 0.997/0.996 | 0.994 | 1.003 |
| `regexp_word_bound_scripts` | 1.004/1.004 | 1.006 | 1.000 |

The cases that stood above 1 per cent in more than one count, or near
it, with six rounds of five readings:

| case | plain, min/median | control | aligned, min/median | control |
|---|--:|--:|--:|--:|
| `regexp_start` | 1.012/1.010 | 1.002 | 1.009/1.005 | 1.002 |
| `regexp_filter_path` | 1.013/1.011 | 1.005 | 1.011/1.010 | 1.005 |
| `regexp_filter_host` | 0.997/0.990 | 1.008 | 1.015/1.010 | 1.002 |
| `regexp_ci_filter_path` | 1.005/1.009 | 1.012 | 1.006/1.011 | 1.004 |

**No case passes the threshold.** `regexp_start` and
`regexp_filter_path` cost about 1 per cent more cycles, 0.3 to 0.8 per
cent beyond the control: `regexp_start` some 10 cycles a row of 1 040,
half of them gone with aligned code, and `regexp_filter_path` one cycle
a row of 125, at the same instructions. Two more flags of a single count
did not repeat: `regexp_q29` in `ab-kqx9ng`, which read 1.000 in
`ab-2Psq1y` and 0.989 in `ab-LVPmPB`, with aligned code; and
`regexp_nth` in `ab-LVPmPB`, at 0.999 by the median against a control of
0.976, which read 0.983 in `ab-kqx9ng`. The plans of a case are the same
on both sides, Tessera's batch nodes in each.

Runs under [family](family): the reports of all; the raw counts and the
plans of `ab-kqx9ng`, `ab-3BYTut` and `ab-LVPmPB`, and of the
instructions at the end, `ab-SIfpTV` and `ab-atyoZ7`. The counts of six
rounds are `ab-6ja6e0` and `ab-1UEbdQ`, and with aligned code
`ab-WKGUjJ` and `ab-2Fq2Lw`. In `ab-2Psq1y`, `ab-Suid4E` and
`ab-JaRVhA` the base was six commits on the spill ahead of the branch's
own, as `main` had moved: they decide nothing alone.

## The machine code

`tessera-bench --base 62cf88c3 --disasm --module kernels` after the
repair ([disasm/disasm-ttWTHP.txt](disasm/disasm-ttWTHP.txt)): 4 532
functions the same, 30 changed, 2 only at the base, 2 only at the end.

- The loop over the strings of a batch is the base's but for registers.
  `find_batch` and `find_batch_from` gain a path marked cold, which
  clears the slot of the string a budget ended in.
- The sizing of a replacement, `Replacement::length`, has longer loops
  over its strings and parts, as it reads the answer's state and its
  match in one step: 3 to 5 instructions more a string over the whole
  query, as `regexp_host` and `regexp_q29` count.
- The next match of a string makes two calls of the C library fewer. The
  listing shows such calls, of `memcpy` and `bzero`, under the name of
  another function, `_writev+OFF`, so a search of it for `memcpy` finds
  none: the clearing above was missed there first and found by the
  count.
- The parser, which reads the facts a caller gives, changed as the
  change asks; it runs once a pattern.
