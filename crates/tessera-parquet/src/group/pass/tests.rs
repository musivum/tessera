use std::rc::Rc;

use datum_arrow::{Comparison, oid};
use parquet::basic::Encoding;
use proptest::prelude::*;

use super::*;
use crate::clause::ClauseKind;
use crate::column::map_column;
use crate::file::ParquetFile;
use crate::group::tests::{file, number, request, sqlstate, string};
use crate::group::{Places, Rows};
use crate::testing::{self, Column, Options, Values};

/// A clause of the tests below: of the column of numbers `n` or of
/// strings `s`, as the source checks it.
#[derive(Clone, Debug)]
enum Clause {
    Compare(Comparison, i64),
    In(Vec<i64>),
    IsNull(bool),
    Bytes(bool, Vec<u8>),
    Like(bool),
}

impl Clause {
    /// The reader's column the clause reads.
    fn column(&self) -> usize {
        match self {
            Clause::Compare(..) | Clause::In(_) | Clause::IsNull(_) => 0,
            Clause::Bytes(..) | Clause::Like(_) => 1,
        }
    }

    /// Its test of the column of `file`.
    fn test(&self, file: &ParquetFile) -> Rc<ClauseTest> {
        let n = map_column(file, &request("n", oid::INT8)).unwrap();
        let s = map_column(file, &request("s", oid::TEXT)).unwrap();
        Rc::new(match self {
            Clause::Compare(op, value) => {
                ClauseTest::new(&n, ClauseKind::Compare(*op), &[Some(*value)]).unwrap()
            }
            Clause::In(values) => {
                let values: Vec<_> = values.iter().copied().map(Some).collect();
                ClauseTest::new(&n, ClauseKind::In, &values).unwrap()
            }
            Clause::IsNull(true) => ClauseTest::new(&n, ClauseKind::IsNull, &[]).unwrap(),
            Clause::IsNull(false) => ClauseTest::new(&n, ClauseKind::IsNotNull, &[]).unwrap(),
            Clause::Bytes(equal, value) => {
                let kind = if *equal {
                    ClauseKind::BytesEq
                } else {
                    ClauseKind::BytesNe
                };
                ClauseTest::of_bytes(&s, kind, Some(value)).unwrap()
            }
            Clause::Like(matches) => {
                let kind = if *matches {
                    ClauseKind::Like
                } else {
                    ClauseKind::NotLike
                };
                ClauseTest::of_bytes(&s, kind, Some(b"row%")).unwrap()
            }
        })
    }

    /// Whether the row `row` of the file passes, as PostgreSQL decides.
    fn passes(&self, row: usize) -> bool {
        let (n, s) = (number(row), string(row));
        match self {
            Clause::Compare(op, value) => n.is_some_and(|n| match op {
                Comparison::Eq => n == *value,
                Comparison::Ne => n != *value,
                Comparison::Lt => n < *value,
                Comparison::Le => n <= *value,
                Comparison::Gt => n > *value,
                Comparison::Ge => n >= *value,
            }),
            Clause::In(values) => n.is_some_and(|n| values.contains(&n)),
            Clause::IsNull(null) => n.is_none() == *null,
            Clause::Bytes(equal, value) => s.is_some_and(|s| (s == *value) == *equal),
            Clause::Like(matches) => s.is_some_and(|s| s.starts_with(b"row") == *matches),
        }
    }
}

fn clause() -> impl Strategy<Value = Clause> {
    let op = prop::sample::select(vec![
        Comparison::Eq,
        Comparison::Ne,
        Comparison::Lt,
        Comparison::Le,
        Comparison::Gt,
        Comparison::Ge,
    ]);
    // Values within the column's and past them, some no row holds.
    let value = -700i64..4000;
    prop_oneof![
        (op, value.clone()).prop_map(|(op, v)| Clause::Compare(op, v)),
        prop::collection::btree_set(value, 1..6)
            .prop_map(|set| Clause::In(set.into_iter().collect())),
        any::<bool>().prop_map(Clause::IsNull),
        (
            any::<bool>(),
            prop::sample::select(vec![&b"alpha"[..], b"", b"row 3", b"absent"])
        )
            .prop_map(|(equal, value)| Clause::Bytes(equal, value.to_vec())),
        any::<bool>().prop_map(Clause::Like),
    ]
}

/// A reader of the columns `n` and `s` of `file`, windows of `window`
/// rows.
fn reader(file: &ParquetFile, window: usize) -> GroupReader {
    let columns = [
        map_column(file, &request("n", oid::INT8)).unwrap(),
        map_column(file, &request("s", oid::TEXT)).unwrap(),
    ];
    GroupReader::new(file, &columns, window).unwrap()
}

fn tests_of(file: &ParquetFile, clauses: &[Clause]) -> Vec<(usize, Rc<ClauseTest>)> {
    clauses.iter().map(|c| (c.column(), c.test(file))).collect()
}

/// A group of more rows than a mask holds bits is refused at the first
/// window of its steps, `54000`: the footer's steps allocate no mask.
#[test]
fn a_group_past_the_rows_of_a_mask_is_refused_at_its_first_window() {
    let dir = tempfile::tempdir().unwrap();
    drop(file(dir.path(), 100, 100, 50, true));
    let rewrite = crate::testing::Rewrite {
        first_group_rows: Some(i64::try_from(super::super::MAX_GROUP_ROWS + 1).unwrap()),
        ..crate::testing::Rewrite::default()
    };
    crate::testing::rewrite_footer(&dir.path().join("group.parquet"), rewrite).unwrap();
    let file = ParquetFile::open(&dir.path().join("group.parquet")).unwrap();
    let mut group = reader(&file, 128);
    let tests = tests_of(&file, &[Clause::Compare(Comparison::Gt, 0)]);
    group.start_selecting(0, &tests).unwrap();
    // The statistics, then the dictionary.
    assert_eq!(group.select().unwrap().ready, None);
    assert_eq!(group.select().unwrap().ready, None);
    assert_eq!(sqlstate(group.select()), "54000");
    assert_eq!(sqlstate(group.select()), "XX000");
}

/// The windows the pass reads, row by row: of each clause column in
/// turn, those that hold a row the columns before it left, until a column
/// leaves none; and the columns it passes over, a step a window each.
fn windows_read(clauses: &[Clause], first: usize, len: usize, window: usize) -> (usize, usize) {
    let mut columns: Vec<usize> = clauses.iter().map(Clause::column).collect();
    columns.sort_unstable();
    columns.dedup();
    let mut left: Vec<usize> = (0..len).collect();
    let (mut read, mut passed) = (0, 0);
    for column in columns {
        if left.is_empty() {
            break;
        }
        passed += 1;
        let mut windows: Vec<usize> = left.iter().map(|r| r / window).collect();
        windows.dedup();
        read += windows.len();
        left.retain(|&r| {
            clauses
                .iter()
                .filter(|c| c.column() == column)
                .all(|c| c.passes(first + r))
        });
    }
    (read, passed)
}

/// The steps of a group until it is ready, and the last.
fn run_steps(group: &mut GroupReader) -> (Vec<Step>, Ready) {
    let mut steps = Vec::new();
    loop {
        let step = group.select().unwrap();
        steps.push(step);
        if let Some(ready) = step.ready {
            return (steps, ready);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Any clauses over any groups and windows: the steps select the rows
    /// that pass every clause, row by row, or rule the group out, or end
    /// with no row where none passes; a step reads one window at most:
    /// the steps that read are as many as the windows of each column that
    /// hold a row left, counted row by row; a group ruled out reads none. Safe code alone: not under Miri,
    /// where its cases would take long.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn steps_select_the_rows_every_clause_passes(
        rows in 1usize..1400,
        group_rows in prop::sample::select(vec![200usize, 700, 1400]),
        window in prop::sample::select(vec![64usize, 128, 1024]),
        page_rows in prop::sample::select(vec![50usize, 300]),
        dictionary in any::<bool>(),
        clauses in prop::collection::vec(clause(), 1..4),
    ) {
        let dir = tempfile::tempdir().unwrap();
        let file = file(dir.path(), rows, group_rows, page_rows, dictionary);
        let mut group = reader(&file, window);
        let tests = tests_of(&file, &clauses);
        let groups = file.metadata().num_row_groups();
        let mut first = 0;
        for g in 0..groups {
            let len = usize::try_from(file.group_rows(g).unwrap()).unwrap();
            group.start_selecting(g, &tests).unwrap();
            let (steps, ready) = run_steps(&mut group);
            let windows = len.div_ceil(window);
            // The statistics, a dictionary a clause, a window of each
            // column a step at most.
            prop_assert!(steps.len() <= 1 + clauses.len() + 2 * windows);
            let reads = steps.iter().filter(|s| s.read).count();
            let expected: Vec<usize> = (0..len)
                .filter(|&r| clauses.iter().all(|c| c.passes(first + r)))
                .collect();
            match ready {
                Ready::Selected => {
                    let selection = group.selection().unwrap().unwrap();
                    let selected: Vec<usize> = (0..len)
                        .filter(|&r| selection[r / 64] >> (r % 64) & 1 == 1)
                        .collect();
                    prop_assert_eq!(selected, expected);
                    let (read, columns) = windows_read(&clauses, first, len, window);
                    prop_assert_eq!(reads, read);
                    prop_assert_eq!(steps.len(), 1 + clauses.len() + columns * windows);
                }
                Ready::RuledOut => {
                    prop_assert!(expected.is_empty());
                    prop_assert!(steps.iter().all(|s| !s.read));
                    prop_assert!(steps.len() <= 1 + clauses.len());
                }
                Ready::NoRow => {
                    prop_assert!(expected.is_empty());
                    let (read, columns) = windows_read(&clauses, first, len, window);
                    prop_assert_eq!(reads, read);
                    prop_assert_eq!(steps.len(), 1 + clauses.len() + columns * windows);
                }
            }
            first += len;
        }
    }
}

/// A group whose footer's statistics show no row passes is ruled out by
/// the first step, which reads nothing, no dictionary of a clause before
/// it either; no row of it can be asked, and it has no selection.
#[test]
fn a_group_its_statistics_rule_out_takes_one_step_and_reads_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 300, 300, 50, true);
    let mut group = reader(&file, 128);
    let tests = tests_of(
        &file,
        &[Clause::Like(true), Clause::Compare(Comparison::Lt, -10_000)],
    );
    // Each call refused fails the group, so each has a group of its own.
    let rule_out = |group: &mut GroupReader| {
        group.start_selecting(0, &tests).unwrap();
        assert_eq!(
            group.select().unwrap(),
            Step {
                read: false,
                every_row: false,
                ready: Some(Ready::RuledOut),
            }
        );
    };
    rule_out(&mut group);
    assert_eq!(sqlstate(group.selection()), "XX000");
    rule_out(&mut group);
    let need = [1u64];
    let rows = Rows {
        window: 0,
        len: 128,
        places: Places::Run { first: 0, n: 1 },
        need: &need,
    };
    let (mut values, mut isnull) = ([0u64], [false]);
    assert_eq!(
        sqlstate(group.values(0, &rows, &mut values, &mut isnull)),
        "XX000"
    );
}

/// A dictionary rules a group out in a step of its own, after the
/// statistics and the dictionaries of the clauses before it.
#[test]
fn a_dictionary_rules_a_group_out_in_a_step_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 300, 300, 50, true);
    let mut group = reader(&file, 128);
    let tests = tests_of(
        &file,
        &[
            Clause::Compare(Comparison::Gt, -10_000),
            Clause::Bytes(true, b"absent".to_vec()),
        ],
    );
    group.start_selecting(0, &tests).unwrap();
    let (steps, ready) = run_steps(&mut group);
    assert_eq!(ready, Ready::RuledOut);
    assert_eq!(steps.len(), 3);
    assert!(steps.iter().all(|s| !s.read));
}

/// The pass ends at a column that leaves no row: the columns after it are
/// not read.
#[test]
fn the_pass_ends_at_a_column_that_leaves_no_row() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 1000, 1000, 50, false);
    let mut group = reader(&file, 128);
    // No row holds -499, within the column's least and greatest values.
    let tests = tests_of(
        &file,
        &[Clause::Like(true), Clause::Compare(Comparison::Eq, -499)],
    );
    group.start_selecting(0, &tests).unwrap();
    let (steps, ready) = run_steps(&mut group);
    assert_eq!(ready, Ready::NoRow);
    // The statistics, two dictionaries, then the 8 windows of `n` alone.
    assert_eq!(steps.len(), 3 + 8);
    assert_eq!(steps.iter().filter(|s| s.read).count(), 8);
}

/// A later column is read through a reader of every row where the rows
/// the columns before it left run short, and through a reader of those
/// rows where they run long; a window with no row left is passed unread.
#[test]
fn a_later_column_of_short_runs_is_read_through_a_reader_of_every_row() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 1000, 1000, 50, false);
    let mut group = reader(&file, 128);
    // Every other row: runs of one row; theirs are no strings of `row`.
    let even: Vec<i64> = (0..1000).step_by(2).filter_map(number).collect();
    let tests = tests_of(&file, &[Clause::In(even), Clause::Like(false)]);
    group.start_selecting(0, &tests).unwrap();
    let (steps, ready) = run_steps(&mut group);
    assert_eq!(ready, Ready::Selected);
    assert_eq!(steps.iter().filter(|s| s.every_row).count(), 1);
    assert!(steps[3 + 8].every_row, "the first window of `s`");
    // The row 400 alone, as the `NULL` of every seventh number cuts any
    // range into short runs: three runs, and the windows without it
    // passed.
    let tests = tests_of(
        &file,
        &[
            Clause::Compare(Comparison::Eq, number(400).unwrap()),
            Clause::Like(false),
        ],
    );
    group.start_selecting(0, &tests).unwrap();
    let (steps, ready) = run_steps(&mut group);
    assert_eq!(ready, Ready::Selected);
    assert!(steps.iter().all(|s| !s.every_row));
    let of_s = &steps[3 + 8..];
    assert_eq!(of_s.len(), 8);
    assert_eq!(
        of_s.iter().map(|s| s.read).collect::<Vec<_>>(),
        [false, false, false, true, false, false, false, false]
    );
}

/// The threshold of short runs is strict: a later column whose window
/// holds 32 rows for each run of the rows left and passed over is read
/// for the rows left, one with fewer through a reader of every row.
#[test]
fn a_later_column_at_the_threshold_of_short_runs_reads_the_rows_left() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 64, 64, 50, false);
    let mut group = reader(&file, 64);
    let every_row = |group: &mut GroupReader, rows: [usize; 3]| {
        let values = rows.iter().filter_map(|&r| number(r)).collect();
        let tests = tests_of(&file, &[Clause::In(values), Clause::Like(false)]);
        group.start_selecting(0, &tests).unwrap();
        let (steps, ready) = run_steps(group);
        assert_eq!(ready, Ready::Selected);
        // The statistics, two dictionaries, the one window of each column.
        assert_eq!(steps.len(), 5);
        steps.iter().filter(|s| s.every_row).count()
    };
    // The rows 0 to 2, two runs in a window of 64 rows: 64 = 2 * 32.
    assert_eq!(every_row(&mut group, [0, 1, 2]), 0);
    // The rows 4 to 6, three runs: 64 < 3 * 32.
    assert_eq!(every_row(&mut group, [4, 5, 6]), 1);
}

/// The selection made serves the asks of the group's columns: the values
/// of the rows it sets in a window are those of the file's rows.
#[test]
fn the_rows_selected_are_asked_as_any_selection_s() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 1000, 1000, 50, true);
    let mut group = reader(&file, 128);
    let clauses = [
        Clause::Compare(Comparison::Lt, number(600).unwrap()),
        Clause::Like(true),
    ];
    group
        .start_selecting(0, &tests_of(&file, &clauses))
        .unwrap();
    assert_eq!(run_steps(&mut group).1, Ready::Selected);
    let selection = group.selection().unwrap().unwrap().to_vec();
    let window = 256;
    let places: Vec<u16> = (0..128u16)
        .filter(|&p| {
            let r = window + usize::from(p);
            selection[r / 64] >> (r % 64) & 1 == 1
        })
        .take(64)
        .collect();
    assert!(!places.is_empty());
    let need = [u64::MAX];
    let rows = Rows {
        window,
        len: 128,
        places: Places::Each(&places),
        need: &need,
    };
    let (mut values, mut isnull) = ([0u64; 64], [false; 64]);
    group.values(0, &rows, &mut values, &mut isnull).unwrap();
    for (i, &p) in places.iter().enumerate() {
        let row = window + usize::from(p);
        assert!(clauses.iter().all(|c| c.passes(row)));
        assert_eq!(values[i], number(row).unwrap() as u64);
    }
}

/// No rows are asked while the steps go on; a call that fails, a step
/// whose test fails among them, leaves the reader aimed at no group until
/// it is aimed again; and a reader aimed otherwise takes no step.
#[test]
fn calls_refused_while_selecting_and_after_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let file = file(dir.path(), 300, 300, 50, false);
    let mut group = reader(&file, 128);
    let tests = tests_of(&file, &[Clause::Like(true)]);
    let past = [(2, Rc::clone(&tests[0].1))];
    assert_eq!(sqlstate(group.start_selecting(0, &past)), "XX000");
    assert_eq!(
        sqlstate(reader(&file, 100).start_selecting(0, &tests)),
        "XX000"
    );
    // With no clause, every row is selected.
    let mut no_clause = reader(&file, 128);
    no_clause.start_selecting(0, &[]).unwrap();
    assert_eq!(run_steps(&mut no_clause).1, Ready::Selected);
    assert_eq!(no_clause.selection().unwrap(), None);
    assert_eq!(sqlstate(group.start_selecting(1, &tests)), "XX000");
    group.start_selecting(0, &tests).unwrap();
    assert_eq!(sqlstate(group.selection()), "XX000");
    assert_eq!(sqlstate(group.select()), "XX000");
    group.start_selecting(0, &tests).unwrap();
    let need = [1u64];
    let rows = Rows {
        window: 0,
        len: 128,
        places: Places::Run { first: 0, n: 1 },
        need: &need,
    };
    let (mut values, mut isnull) = ([0u64], [false]);
    assert_eq!(
        sqlstate(group.values(0, &rows, &mut values, &mut isnull)),
        "XX000"
    );
    assert_eq!(sqlstate(group.select()), "XX000");
    // A test of the numbers given for the strings fails at its window.
    let numbers = Clause::Compare(Comparison::Gt, 0).test(&file);
    group.start_selecting(0, &[(1, numbers)]).unwrap();
    let failed = loop {
        match group.select() {
            Ok(step) => assert!(step.ready.is_none()),
            Err(error) => break error,
        }
    };
    assert_eq!(failed.sqlstate(), "XX000");
    assert_eq!(sqlstate(group.select()), "XX000");
    group.start_selecting(0, &tests).unwrap();
    assert_eq!(run_steps(&mut group).1, Ready::Selected);
    assert_eq!(sqlstate(group.select()), "XX000");
    // Aimed with a selection, or none, the reader takes no step.
    group.start(0, None).unwrap();
    assert_eq!(group.selection().unwrap(), None);
    assert_eq!(sqlstate(group.select()), "XX000");
    group.start(0, Some(&[1, 0, 0, 0, 0])).unwrap();
    assert_eq!(group.selection().unwrap(), Some(&[1u64, 0, 0, 0, 0][..]));
}

/// The runs of a selection and the rows of the windows that hold one of
/// its rows, which choose a later column's reader.
#[test]
fn runs_and_live_rows_of_a_selection() {
    assert_eq!(runs(&[], 0), 0);
    assert_eq!(runs(&[u64::MAX, 0b111], 67), 1);
    assert_eq!(runs(&[0b0110], 4), 3);
    assert_eq!(runs(&[1u64 << 63, 1], 65), 2);
    assert_eq!(runs(&[0b101], 3), 3);
    assert_eq!(runs(&[1u64 << 63], 64), 2);
    assert_eq!(live_rows(&[0, 0, 0, 1], 200, 64), 8);
    assert_eq!(live_rows(&[1, 0, 0, 1 << 7], 200, 64), 72);
    assert_eq!(live_rows(&[0, 0], 100, 128), 0);
    let mut out = [0b1011u64];
    clear_failed(&mut out, &[0b1010], &[0b10]);
    assert_eq!(out, [0b1001]);
    let mut mask = [0u64; 2];
    set_first(&mut mask, 70);
    assert_eq!(mask, [u64::MAX, 0b11_1111]);
}

/// A later column whose pages the `parquet` crate refuses to skip values
/// of, the deltas of a miniblock one value that passes 32 bits in sum, is
/// read all the same: for a few rows left, and through a reader of every
/// row, which passes a window with no row left. Safe code alone: not
/// under Miri, where its rows would take minutes.
#[test]
#[cfg_attr(miri, ignore)]
fn a_later_column_is_read_in_pages_the_crate_cannot_skip_in() {
    let value =
        |row: i64| i32::from_le_bytes(*(row * 70_000_000).to_le_bytes().first_chunk().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("steps.parquet");
    let columns = [
        Column::new("i", Values::Int32((0..4000).map(Some).collect())),
        Column::new(
            "v",
            Values::Int32((0..4000).map(|r| Some(value(r))).collect()),
        ),
    ];
    let options = Options {
        page_rows: Some(1000),
        encoding: Some(Encoding::DELTA_BINARY_PACKED),
        ..Options::new(4000, false)
    };
    testing::write_with(&path, &columns, options).unwrap();
    let file = ParquetFile::open(&path).unwrap();
    let i = map_column(&file, &request("i", oid::INT4)).unwrap();
    let v = map_column(&file, &request("v", oid::INT4)).unwrap();
    let mut group = GroupReader::new(&file, &[i.clone(), v.clone()], 1024).unwrap();
    let short_runs = (0..4000).filter(|r| r % 2 == 1 && !(1024..2048).contains(r));
    for (kept, every_row) in [
        (vec![50, 1500, 1501, 3999], false),
        (short_runs.collect::<Vec<i64>>(), true),
    ] {
        let values: Vec<_> = kept.iter().copied().map(Some).collect();
        let kind = ClauseKind::Compare(Comparison::Ge);
        let tests = [
            (
                0,
                Rc::new(ClauseTest::new(&i, ClauseKind::In, &values).unwrap()),
            ),
            (1, Rc::new(ClauseTest::new(&v, kind, &[Some(0)]).unwrap())),
        ];
        group.start_selecting(0, &tests).unwrap();
        let (steps, ready) = run_steps(&mut group);
        assert_eq!(ready, Ready::Selected);
        assert_eq!(steps.iter().any(|s| s.every_row), every_row);
        let selection = group.selection().unwrap().unwrap();
        for row in 0..4000 {
            let r = usize::try_from(row).unwrap();
            assert_eq!(
                selection[r / 64] >> (r % 64) & 1 == 1,
                kept.contains(&row) && value(row) >= 0,
                "row {row}"
            );
        }
    }
}
