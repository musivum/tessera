use std::mem::MaybeUninit;
use std::ptr;

use datum_arrow::{mask_words, oid};

use super::*;
use crate::c::tests::{column, open, status, text};
use crate::c::{
    tess_parquet_column_free, tess_parquet_file_free, tess_parquet_hold_free, tess_parquet_test,
    tess_parquet_test_free, tess_parquet_test_holds,
};
use crate::testing::{self, Column, Values};

/// A file of ten rows in one group: `n`, an int8 of ten times the row,
/// `NULL` at row 4; `s`, a text of "r" and the row.
fn ten_rows(dir: &std::path::Path) -> *mut FileHandle {
    let path = dir.join("ten.parquet");
    let n = Column::new(
        "n",
        Values::Int64((0..10).map(|r| (r != 4).then_some(r * 10)).collect()),
    );
    let s = Column::new(
        "s",
        Values::Bytes(
            (0..10)
                .map(|r| Some(format!("r{r}").into_bytes()))
                .collect(),
        ),
    );
    testing::write(&path, &[n, s], 10, false).unwrap();
    open(&path)
}

/// The group of `columns` of `file`, windows of `window` rows.
pub(in crate::c) fn group_of(
    file: *const FileHandle,
    columns: &[*mut ColumnHandle],
    window: usize,
) -> *mut GroupHandle {
    let handles: Vec<*const ColumnHandle> = columns.iter().map(|&c| c.cast_const()).collect();
    let mut out = ptr::null_mut();
    let mut st = status();
    assert!(unsafe {
        tess_parquet_group(
            file,
            handles.as_ptr(),
            handles.len(),
            window,
            &mut out,
            &mut st,
        )
    });
    out
}

pub(in crate::c) fn start(
    group: *mut GroupHandle,
    selection: Option<&[u64]>,
) -> Result<(), String> {
    let mut st = status();
    let (ptr, len) = selection.map_or((ptr::null(), 0), |s| (s.as_ptr(), s.len()));
    if unsafe { tess_parquet_group_start(group, 0, ptr, len, ptr::null(), ptr::null(), 0, &mut st) }
    {
        Ok(())
    } else {
        Err(text(&st.sqlstate))
    }
}

/// The rows of a window of `len` rows from `window`: at `places`, or a
/// run of `n` from `first` where it is `None`.
pub(in crate::c) fn rows(
    window: u64,
    len: usize,
    places: Option<&[u16]>,
    first: usize,
    n: usize,
    need: &[u64],
) -> CRows {
    CRows {
        window,
        len,
        places: places.map_or(ptr::null(), <[u16]>::as_ptr),
        first,
        n: places.map_or(n, <[u16]>::len),
        need: need.as_ptr(),
        need_words: need.len(),
    }
}

/// A failed call's SQLSTATE and the row of its status.
pub(in crate::c) type Failed = (String, i64);

/// The values of `rows` of `column`, with the call's read flag, or the
/// status's SQLSTATE and row.
pub(in crate::c) fn values(
    group: *mut GroupHandle,
    column: usize,
    rows: &CRows,
) -> Result<(Vec<Option<u64>>, bool), Failed> {
    let mut values = vec![7u64; rows.n];
    let mut isnull = vec![false; rows.n];
    let mut read = false;
    let mut st = status();
    let ok = unsafe {
        tess_parquet_group_values(
            group,
            column,
            rows,
            values.as_mut_ptr(),
            isnull.as_mut_ptr(),
            rows.n,
            &mut read,
            &mut st,
        )
    };
    if !ok {
        return Err((text(&st.sqlstate), st.row));
    }
    let made = values
        .iter()
        .zip(&isnull)
        .map(|(&v, &null)| (!null).then_some(v))
        .collect();
    Ok((made, read))
}

/// The bytes of the arena the text of the rows asked needs, and whether
/// each of them is `NULL`.
fn sized(
    group: *mut GroupHandle,
    column: usize,
    rows: &CRows,
) -> Result<(usize, Vec<bool>), Failed> {
    let mut isnull = vec![false; rows.n];
    let (mut bytes, mut read) = (0usize, false);
    let mut st = status();
    if !unsafe {
        tess_parquet_group_text_size(
            group,
            column,
            rows,
            isnull.as_mut_ptr(),
            rows.n,
            &mut bytes,
            &mut read,
            &mut st,
        )
    } {
        return Err((text(&st.sqlstate), st.row));
    }
    Ok((bytes, isnull))
}

/// The bytes of the arena the text of the rows asked needs.
pub(in crate::c) fn text_size(
    group: *mut GroupHandle,
    column: usize,
    rows: &CRows,
) -> Result<usize, Failed> {
    sized(group, column, rows).map(|(bytes, _)| bytes)
}

/// The text of `rows` of `column`, sized then written, or the status's
/// SQLSTATE and row.
pub(in crate::c) fn texts(
    group: *mut GroupHandle,
    column: usize,
    rows: &CRows,
) -> Result<Vec<Option<Vec<u8>>>, Failed> {
    let (bytes, isnull) = sized(group, column, rows)?;
    let mut st = status();
    let mut arena = vec![0u32; bytes.div_ceil(4).max(1)];
    let mut values = vec![0u64; rows.n];
    if !unsafe {
        tess_parquet_group_text(
            group,
            column,
            arena.as_mut_ptr().cast(),
            arena.len() * 4,
            values.as_mut_ptr(),
            rows.n,
            &mut st,
        )
    } {
        return Err((text(&st.sqlstate), st.row));
    }
    Ok(values
        .iter()
        .zip(&isnull)
        .map(|(&datum, &null)| {
            // A short header: the length, header included.
            (!null).then(|| unsafe {
                let at = datum as *const u8;
                let size = crate::values::short_size(*at).expect("a short header");
                std::slice::from_raw_parts(at.add(1), size - 1).to_vec()
            })
        })
        .collect())
}

/// What a call of the bytes form gave: of each row asked, whether it is
/// `NULL`, the place of its bytes, their count and its index, the outputs
/// filled before with `true`, null, 9 and -1; the window's count of
/// dictionary values, its number, and the reference that holds the bytes.
pub(in crate::c) struct Given {
    pub(in crate::c) isnull: Vec<bool>,
    pub(in crate::c) data: Vec<*const u8>,
    pub(in crate::c) lengths: Vec<u32>,
    pub(in crate::c) indexes: Vec<i32>,
    pub(in crate::c) nvalues: u32,
    pub(in crate::c) number: u64,
    pub(in crate::c) hold: *mut HoldHandle,
}

impl Given {
    /// The bytes of the `i`th row asked, `None` where it is `NULL` or was
    /// not needed.
    pub(in crate::c) fn row(&self, i: usize) -> Option<Vec<u8>> {
        // SAFETY: the bytes of the window's array, which the reference
        // keeps.
        (!self.isnull[i])
            .then(|| unsafe { std::slice::from_raw_parts(self.data[i], self.lengths[i] as usize) })
            .map(<[u8]>::to_vec)
    }
}

/// The bytes form of `rows` of `column`, or the status's SQLSTATE and
/// row.
pub(in crate::c) fn bytes(
    group: *mut GroupHandle,
    column: usize,
    rows: &CRows,
) -> Result<Given, Failed> {
    let n = rows.n;
    let mut given = Given {
        isnull: vec![true; n],
        data: vec![ptr::null(); n],
        lengths: vec![9; n],
        indexes: vec![-1; n],
        nvalues: 0,
        number: 0,
        hold: ptr::null_mut(),
    };
    let mut out = BytesOut {
        data: given.data.as_mut_ptr(),
        lengths: given.lengths.as_mut_ptr(),
        indexes: given.indexes.as_mut_ptr(),
        len: n,
        nvalues: u32::MAX,
        number: u64::MAX,
    };
    let mut read = false;
    let mut st = status();
    if !unsafe {
        tess_parquet_group_bytes(
            group,
            column,
            rows,
            given.isnull.as_mut_ptr(),
            &mut out,
            &mut given.hold,
            &mut read,
            &mut st,
        )
    } {
        // A failure writes no output, of one value or of a row.
        assert_eq!((out.nvalues, out.number), (u32::MAX, u64::MAX));
        assert!(given.hold.is_null());
        assert!(given.isnull.iter().all(|&null| null));
        assert!(given.data.iter().all(|p| p.is_null()));
        assert!(given.lengths.iter().all(|&l| l == 9));
        assert!(given.indexes.iter().all(|&i| i == -1));
        return Err((text(&st.sqlstate), st.row));
    }
    (given.nvalues, given.number) = (out.nvalues, out.number);
    Ok(given)
}

#[test]
fn values_text_and_bytes_in_the_order_asked() {
    let dir = tempfile::tempdir().unwrap();
    let file = ten_rows(dir.path());
    let n = column(file, "n", oid::INT8, -1).unwrap();
    let s = column(file, "s", oid::TEXT, -1).unwrap();
    let group = group_of(file, &[n, s], 10);
    // The group keeps its own references: the columns may go first.
    unsafe { tess_parquet_column_free(n) };
    unsafe { tess_parquet_column_free(s) };
    start(group, Some(&[0b11_0101_0110])).unwrap();
    let all = [u64::MAX];
    let asked = rows(0, 10, Some(&[8, 1, 4]), 0, 0, &all);
    assert_eq!(
        values(group, 0, &asked),
        Ok((vec![Some(80), Some(10), None], true))
    );
    // Held: no read; a row not needed keeps its output.
    let some = [0b10u64];
    let asked = rows(0, 10, Some(&[2, 9]), 0, 0, &some);
    assert_eq!(
        values(group, 0, &asked),
        Ok((vec![Some(7), Some(90)], false))
    );
    let asked = rows(0, 10, Some(&[9, 2]), 0, 0, &all);
    assert_eq!(
        texts(group, 1, &asked),
        Ok(vec![Some(b"r9".to_vec()), Some(b"r2".to_vec())])
    );
    // A run of the rows the selection sets, every row.
    start(group, None).unwrap();
    let run = rows(0, 10, None, 3, 3, &all);
    assert_eq!(
        values(group, 0, &run),
        Ok((vec![Some(30), None, Some(50)], true))
    );
    // The bytes form: a reference that holds the bytes, none where no row
    // is needed.
    let holds = tess_parquet_test_holds();
    let mut isnull = [true; 2];
    let mut data = [ptr::null(); 2];
    let (mut lengths, mut indexes) = ([9u32; 2], [-1i32; 2]);
    let mut out = BytesOut {
        data: data.as_mut_ptr(),
        lengths: lengths.as_mut_ptr(),
        indexes: indexes.as_mut_ptr(),
        len: 2,
        nvalues: 5,
        number: 5,
    };
    let (mut hold, mut read) = (ptr::null_mut(), false);
    let mut st = status();
    let first = [0b01u64];
    let asked = rows(0, 10, Some(&[6, 1]), 0, 0, &first);
    assert!(unsafe {
        tess_parquet_group_bytes(
            group,
            1,
            &asked,
            isnull.as_mut_ptr(),
            &mut out,
            &mut hold,
            &mut read,
            &mut st,
        )
    });
    assert!(read && !hold.is_null());
    assert_eq!(tess_parquet_test_holds(), holds + 1);
    assert_eq!((out.nvalues, out.number), (0, 0));
    assert_eq!((isnull, lengths, indexes), ([false, true], [2, 9], [0, -1]));
    assert_eq!(unsafe { std::slice::from_raw_parts(data[0], 2) }, b"r6");
    // Forgotten, the window is read again, the reference still holding
    // the bytes of the first.
    assert!(unsafe { tess_parquet_group_test_forget(group, 1, &mut st) });
    let none = [0u64];
    let nothing = rows(0, 10, Some(&[6]), 0, 0, &none);
    let mut second = ptr::null_mut::<HoldHandle>().wrapping_add(1);
    assert!(unsafe {
        tess_parquet_group_bytes(
            group,
            1,
            &nothing,
            isnull.as_mut_ptr(),
            &mut out,
            &mut second,
            &mut read,
            &mut st,
        )
    });
    assert!(!read && second.is_null(), "no row needed, no reference");
    assert_eq!(
        texts(group, 1, &rows(0, 10, Some(&[6]), 0, 0, &all)),
        Ok(vec![Some(b"r6".to_vec())])
    );
    assert_eq!(unsafe { std::slice::from_raw_parts(data[0], 2) }, b"r6");
    unsafe { tess_parquet_hold_free(hold) };
    assert_eq!(tess_parquet_test_holds(), holds);
    unsafe { tess_parquet_group_free(group) };
    unsafe { tess_parquet_file_free(file) };
}

#[test]
fn a_call_that_fails_leaves_the_group_failed_until_it_is_aimed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.parquet");
    testing::write(
        &path,
        &[Column::bytes("s", &[b"ok", b"\xff", b"fine"])],
        3,
        false,
    )
    .unwrap();
    let file = open(&path);
    let s = column(file, "s", oid::TEXT, -1).unwrap();
    let group = group_of(file, &[s], 3);
    let all = [u64::MAX];
    // Aimed at no group yet.
    // The bad row 1 is asked first: its place among the rows asked, 0,
    // is not its place among the rows held, 1.
    let asked = rows(0, 3, Some(&[1, 2]), 0, 0, &all);
    assert_eq!(texts(group, 0, &asked), Err(("XX000".to_owned(), -1)));
    assert_eq!(
        start(group, Some(&[])),
        Err("XX000".to_owned()),
        "a short selection"
    );
    start(group, None).unwrap();
    // The value that is not UTF-8, named by its place among the rows asked.
    assert_eq!(texts(group, 0, &asked), Err(("22021".to_owned(), 0)));
    let fine = rows(0, 3, Some(&[2]), 0, 0, &all);
    assert_eq!(texts(group, 0, &fine), Err(("XX000".to_owned(), -1)));
    let mut st = status();
    assert!(!unsafe { tess_parquet_group_test_forget(group, 0, &mut st) });
    start(group, None).unwrap();
    assert_eq!(texts(group, 0, &fine), Ok(vec![Some(b"fine".to_vec())]));
    // Text written once the column forgot what it sized fails, and fails
    // the group.
    assert!(unsafe { tess_parquet_group_test_forget(group, 0, &mut st) });
    let mut values = [0u64; 1];
    let mut arena = [0u32; 4];
    assert!(!unsafe {
        tess_parquet_group_text(
            group,
            0,
            arena.as_mut_ptr().cast(),
            16,
            values.as_mut_ptr(),
            1,
            &mut st,
        )
    });
    assert_eq!(text(&st.sqlstate), "XX000");
    unsafe { tess_parquet_column_free(s) };
    unsafe { tess_parquet_group_free(group) };
    unsafe { tess_parquet_file_free(file) };
}

#[test]
fn null_pointers_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let file = ten_rows(dir.path());
    let n = column(file, "n", oid::INT8, -1).unwrap();
    let mut st = status();
    let mut out = ptr::null_mut();
    let none: [*const ColumnHandle; 1] = [ptr::null()];
    assert!(!unsafe { tess_parquet_group(ptr::null(), ptr::null(), 0, 10, &mut out, &mut st) });
    assert!(!unsafe { tess_parquet_group(file, ptr::null(), 1, 10, &mut out, &mut st) });
    assert!(!unsafe { tess_parquet_group(file, none.as_ptr(), 1, 10, &mut out, &mut st) });
    assert!(!unsafe { tess_parquet_group(file, ptr::null(), 0, 10, ptr::null_mut(), &mut st) });
    assert!(out.is_null());
    // A group of no column is made, and reads none.
    assert!(unsafe { tess_parquet_group(file, ptr::null(), 0, 10, &mut out, &mut st) });
    unsafe { tess_parquet_group_free(out) };
    let group = group_of(file, &[n], 10);
    let all = [u64::MAX];
    let asked = rows(0, 10, Some(&[1]), 0, 0, &all);
    let (mut value, mut isnull, mut read) = (0u64, false, false);
    assert!(!unsafe {
        tess_parquet_group_start(
            ptr::null_mut(),
            0,
            ptr::null(),
            0,
            ptr::null(),
            ptr::null(),
            0,
            &mut st,
        )
    });
    assert!(!unsafe {
        tess_parquet_group_values(
            ptr::null_mut(),
            0,
            &asked,
            &mut value,
            &mut isnull,
            1,
            &mut read,
            &mut st,
        )
    });
    for null in 0..4 {
        start(group, None).unwrap();
        let ok = unsafe {
            tess_parquet_group_values(
                group,
                0,
                if null == 0 { ptr::null() } else { &asked },
                if null == 1 {
                    ptr::null_mut()
                } else {
                    &mut value
                },
                if null == 2 {
                    ptr::null_mut()
                } else {
                    &mut isnull
                },
                1,
                if null == 3 {
                    ptr::null_mut()
                } else {
                    &mut read
                },
                &mut st,
            )
        };
        assert!(!ok && text(&st.sqlstate) == "XX000", "null {null}");
    }
    unsafe { tess_parquet_group_free(group) };
    unsafe { tess_parquet_group_free(ptr::null_mut()) };
    unsafe { tess_parquet_column_free(n) };
    unsafe { tess_parquet_file_free(file) };
}

/// The outputs of one value, and the status, may be memory the caller has
/// not initialized: the calls write them whole and read none.
#[test]
fn outputs_of_one_value_the_caller_has_not_initialized() {
    let dir = tempfile::tempdir().unwrap();
    let file = ten_rows(dir.path());
    let s = column(file, "s", oid::TEXT, -1).unwrap();
    let mut made = MaybeUninit::<*mut GroupHandle>::uninit();
    let mut st = MaybeUninit::<Status>::uninit();
    let columns = [s.cast_const()];
    assert!(unsafe {
        tess_parquet_group(
            file,
            columns.as_ptr(),
            1,
            10,
            made.as_mut_ptr(),
            st.as_mut_ptr(),
        )
    });
    let group = unsafe { made.assume_init() };
    start(group, None).unwrap();
    let all = [u64::MAX];
    let asked = rows(0, 10, Some(&[3]), 0, 0, &all);
    let mut isnull = [false];
    let (mut bytes, mut read) = (
        MaybeUninit::<usize>::uninit(),
        MaybeUninit::<bool>::uninit(),
    );
    assert!(unsafe {
        tess_parquet_group_text_size(
            group,
            0,
            &asked,
            isnull.as_mut_ptr(),
            1,
            bytes.as_mut_ptr(),
            read.as_mut_ptr(),
            st.as_mut_ptr(),
        )
    });
    assert!(unsafe { read.assume_init() } && unsafe { bytes.assume_init() } > 0);
    let mut data = [ptr::null(); 1];
    let (mut lengths, mut indexes) = ([0u32], [0i32]);
    let mut out = MaybeUninit::<BytesOut>::uninit();
    unsafe {
        let place = out.as_mut_ptr();
        std::ptr::addr_of_mut!((*place).data).write(data.as_mut_ptr());
        std::ptr::addr_of_mut!((*place).lengths).write(lengths.as_mut_ptr());
        std::ptr::addr_of_mut!((*place).indexes).write(indexes.as_mut_ptr());
        std::ptr::addr_of_mut!((*place).len).write(1);
    }
    let mut hold = MaybeUninit::<*mut HoldHandle>::uninit();
    assert!(unsafe {
        tess_parquet_group_bytes(
            group,
            0,
            &asked,
            isnull.as_mut_ptr(),
            out.as_mut_ptr(),
            hold.as_mut_ptr(),
            read.as_mut_ptr(),
            st.as_mut_ptr(),
        )
    });
    let out = unsafe { out.assume_init() };
    assert_eq!((out.nvalues, out.number, lengths[0]), (0, 0, 2));
    unsafe { tess_parquet_hold_free(hold.assume_init()) };
    unsafe { tess_parquet_group_free(group) };
    unsafe { tess_parquet_column_free(s) };
    unsafe { tess_parquet_file_free(file) };
}

/// The bytes form of a window, plain and through a dictionary: each row
/// asked its bytes in place, `NULL` rows marked, an empty value's pointer
/// not null, the dictionary's indexes and count; a row that is not UTF-8
/// fails only when it is asked, and makes no reference; each call that
/// gives bytes makes one, which keeps them after the window is read again
/// and the group freed, as Miri checks.
#[test]
fn the_bytes_form_of_a_window_and_the_reference_that_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.parquet");
    let strings: Vec<Option<Vec<u8>>> = vec![
        Some(b"short".to_vec()),
        None,
        Some(vec![b'x'; 300]),
        Some(Vec::new()),
        Some(b"short".to_vec()),
        Some(b"\xff".to_vec()),
        Some("\u{e9}t\u{e9}".as_bytes().to_vec()),
    ];
    let all = [u64::MAX];
    for dictionary in [false, true] {
        let column_s = Column::new("s", Values::Bytes(strings.clone()));
        testing::write(&path, &[column_s], 7, dictionary).unwrap();
        let file = open(&path);
        let s = column(file, "s", oid::TEXT, -1).unwrap();
        let group = group_of(file, &[s], 7);
        let holds = tess_parquet_test_holds();
        start(group, None).unwrap();
        // The row that is not UTF-8, asked, fails the call at its place.
        let bad = rows(0, 7, Some(&[6, 5, 0]), 0, 0, &all);
        assert_eq!(bytes(group, 0, &bad).err(), Some(("22021".to_owned(), 1)));
        assert_eq!(tess_parquet_test_holds(), holds, "none for a failure");
        // Left out, it does not.
        start(group, None).unwrap();
        let places = [0u16, 1, 2, 3, 4, 6];
        let asked = rows(0, 7, Some(&places), 0, 0, &all);
        let given = bytes(group, 0, &asked).unwrap();
        let again = bytes(group, 0, &asked).unwrap();
        assert_eq!(tess_parquet_test_holds(), holds + 2, "one a call");
        assert_eq!(given.isnull, [false, true, false, false, false, false]);
        assert!(
            given
                .data
                .iter()
                .enumerate()
                .all(|(i, p)| i == 1 || !p.is_null())
        );
        assert_eq!(given.lengths[3], 0);
        if dictionary {
            assert_eq!(given.number, 1);
            assert!(given.nvalues >= 5);
            assert_eq!(given.indexes[0], given.indexes[4], "one value, one index");
            assert!(
                given
                    .indexes
                    .iter()
                    .all(|&i| i >= 0 && (i as u32) < given.nvalues)
            );
        } else {
            assert_eq!((given.nvalues, given.number), (0, 0));
            assert_eq!(given.indexes, [0; 6], "no index for a plain window");
        }
        // The window read again behind the reader, then the group freed:
        // the references alone hold the bytes.
        let mut st = status();
        assert!(unsafe { tess_parquet_group_test_forget(group, 0, &mut st) });
        let third = bytes(group, 0, &asked).unwrap();
        unsafe { tess_parquet_hold_free(third.hold) };
        unsafe { tess_parquet_group_free(group) };
        for (i, &p) in places.iter().enumerate() {
            assert_eq!(given.row(i), strings[usize::from(p)], "row {p}");
        }
        unsafe { tess_parquet_hold_free(given.hold) };
        assert_eq!(tess_parquet_test_holds(), holds + 1, "the group frees none");
        unsafe { tess_parquet_hold_free(again.hold) };
        assert_eq!(tess_parquet_test_holds(), holds);
        unsafe { tess_parquet_column_free(s) };
        unsafe { tess_parquet_file_free(file) };
    }
}

/// References of every kind of window keep their bytes: windows of 20
/// rows under a selection of three rows in four, which the reader slices
/// from its arrays of 20 selected rows and joins across two of them, and
/// a window read behind them, decoded anew; after every ask and the group
/// freed, every place still gives its bytes, as Miri checks, plain and
/// through a dictionary.
#[test]
fn holds_of_sliced_joined_and_backward_windows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("h.parquet");
    let n = 200;
    let strings: Vec<Option<Vec<u8>>> = (0..n)
        .map(|r| Some(format!("value {} {}", r % 37, "y".repeat(r % 5)).into_bytes()))
        .collect();
    // Every row but each fourth.
    let selection = vec![0x7777_7777_7777_7777u64; mask_words(n)];
    let all = [u64::MAX];
    for dictionary in [false, true] {
        let column_s = Column::new("s", Values::Bytes(strings.clone()));
        testing::write(&path, &[column_s], n, dictionary).unwrap();
        let file = open(&path);
        let s = column(file, "s", oid::TEXT, -1).unwrap();
        let group = group_of(file, &[s], 20);
        start(group, Some(&selection)).unwrap();
        let mut kept = Vec::new();
        for window in (0..n).step_by(20).chain([0]) {
            let places: Vec<u16> = (0..20).filter(|r| r % 4 != 3).collect();
            let asked = rows(window as u64, 20, Some(&places), 0, 0, &all);
            kept.push((window, places, bytes(group, 0, &asked).unwrap()));
        }
        unsafe { tess_parquet_group_free(group) };
        for (window, places, given) in kept {
            for (i, &p) in places.iter().enumerate() {
                let row = window + usize::from(p);
                assert_eq!(given.row(i), strings[row], "row {row}");
            }
            unsafe { tess_parquet_hold_free(given.hold) };
        }
        unsafe { tess_parquet_column_free(s) };
        unsafe { tess_parquet_file_free(file) };
    }
}

/// A test of the integer column `column`, of the header's `kind` with
/// the one value `value`.
pub(in crate::c) fn test_of(column: *const ColumnHandle, kind: i32, value: i64) -> *mut TestHandle {
    let mut test = ptr::null_mut();
    let mut st = status();
    assert!(unsafe {
        tess_parquet_test(
            column,
            kind,
            [value].as_ptr(),
            [false].as_ptr(),
            1,
            &mut test,
            &mut st,
        )
    });
    test
}

/// Aims `group` at its group `number` with `tests` of its columns
/// `columns`.
pub(in crate::c) fn aim(
    group: *mut GroupHandle,
    number: usize,
    tests: &[*mut TestHandle],
    columns: &[usize],
    selection: Option<&[u64]>,
) -> Result<(), String> {
    let tests: Vec<*const TestHandle> = tests.iter().map(|&t| t.cast_const()).collect();
    let (ptr, len) = selection.map_or((ptr::null(), 0), |s| (s.as_ptr(), s.len()));
    let mut st = status();
    if unsafe {
        tess_parquet_group_start(
            group,
            number,
            ptr,
            len,
            tests.as_ptr(),
            columns.as_ptr(),
            tests.len(),
            &mut st,
        )
    } {
        Ok(())
    } else {
        Err(text(&st.sqlstate))
    }
}

/// The next step of `group`: whether it read, whether it began a column
/// through a reader of every row, and what the group holds.
pub(in crate::c) fn select(group: *mut GroupHandle) -> Result<(bool, bool, i32), String> {
    // The step is written whole, none of it read.
    let mut step = MaybeUninit::<CStep>::uninit();
    let mut st = status();
    if unsafe { tess_parquet_group_select(group, step.as_mut_ptr(), &mut st) } {
        let step = unsafe { step.assume_init() };
        Ok((step.read, step.every_row, step.ready))
    } else {
        Err(text(&st.sqlstate))
    }
}

/// The selection `group` lends: its first word, or `None` for every row.
pub(in crate::c) fn first_word(group: *mut GroupHandle) -> Result<Option<u64>, String> {
    let mut out = ptr::null();
    let mut st = status();
    if unsafe { tess_parquet_group_selection(group, &mut out, &mut st) } {
        Ok((!out.is_null()).then(|| unsafe { *out }))
    } else {
        Err(text(&st.sqlstate))
    }
}

#[test]
fn steps_and_the_selection_through_the_c_entries() {
    let dir = tempfile::tempdir().unwrap();
    let file = ten_rows(dir.path());
    let n = column(file, "n", oid::INT8, -1).unwrap();
    let group = group_of(file, &[n], 64);
    // n > 30: the rows 5 to 9, as row 4 is NULL.
    let above = test_of(n, 4, 30);
    aim(group, 0, &[above], &[0], None).unwrap();
    // The group keeps its own reference to the test: freed by the caller,
    // the steps still run it. The statistics, the dictionary the column
    // has not, the window.
    unsafe { tess_parquet_test_free(above) };
    assert_eq!(select(group), Ok((false, false, 0)));
    assert_eq!(select(group), Ok((false, false, 0)));
    assert_eq!(select(group), Ok((true, false, 3)));
    assert_eq!(first_word(group), Ok(Some(0b11_1110_0000)));
    // The words lent outlive the asks of the group's rows.
    let (mut lent, mut st) = (ptr::null(), status());
    assert!(unsafe { tess_parquet_group_selection(group, &mut lent, &mut st) });
    let asked = rows(0, 10, Some(&[9, 5]), 0, 0, &[u64::MAX]);
    assert_eq!(
        values(group, 0, &asked),
        Ok((vec![Some(90), Some(50)], true))
    );
    assert_eq!(unsafe { *lent }, 0b11_1110_0000);
    assert_eq!(select(group), Err("XX000".to_owned()), "ready");
    let above = test_of(n, 4, 30);
    aim(group, 0, &[above], &[0], None).unwrap();
    assert_eq!(first_word(group), Err("XX000".to_owned()), "not yet made");
    assert_eq!(select(group), Err("XX000".to_owned()), "failed");
    // n > 1000: no row, as the statistics show.
    let past = test_of(n, 4, 1000);
    aim(group, 0, &[above, past], &[0, 0], None).unwrap();
    assert_eq!(select(group), Ok((false, false, 1)));
    assert_eq!(first_word(group), Err("XX000".to_owned()));
    // n = 35: within the statistics, in no row.
    let between = test_of(n, 0, 35);
    aim(group, 0, &[between], &[0], None).unwrap();
    assert_eq!(select(group), Ok((false, false, 0)));
    assert_eq!(select(group), Ok((false, false, 0)));
    assert_eq!(select(group), Ok((true, false, 2)));
    // With no test, every row or the selection given.
    aim(group, 0, &[], &[], None).unwrap();
    assert_eq!(first_word(group), Ok(None));
    aim(group, 0, &[], &[], Some(&[0b101])).unwrap();
    assert_eq!(first_word(group), Ok(Some(0b101)));
    // Refused: a selection with tests, null tests, a column past the
    // group's, a null output.
    let refused = Err("XX000".to_owned());
    assert_eq!(aim(group, 0, &[above], &[0], Some(&[1])), refused);
    assert_eq!(aim(group, 0, &[ptr::null_mut()], &[0], None), refused);
    assert_eq!(aim(group, 0, &[above], &[1], None), refused);
    let mut st = status();
    assert!(!unsafe {
        tess_parquet_group_start(
            group,
            0,
            ptr::null(),
            0,
            ptr::null(),
            ptr::null(),
            1,
            &mut st,
        )
    });
    aim(group, 0, &[above], &[0], None).unwrap();
    assert!(!unsafe { tess_parquet_group_select(group, ptr::null_mut(), &mut st) });
    assert!(!unsafe { tess_parquet_group_select(ptr::null_mut(), ptr::null_mut(), &mut st) });
    assert!(!unsafe { tess_parquet_group_selection(group, ptr::null_mut(), &mut st) });
    unsafe {
        tess_parquet_test_free(above);
        tess_parquet_test_free(past);
        tess_parquet_test_free(between);
        tess_parquet_group_free(group);
        tess_parquet_column_free(n);
        tess_parquet_file_free(file);
    }
}
