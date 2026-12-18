//! The steps over the clauses that choose a group's rows: the skipping
//! of the group by its footer's statistics, then by each clause's
//! dictionary, then the pass over the clause columns, a window of one
//! column a step, which makes the group's selection.
//!
//! A step reads at most one dictionary page or one window of one column,
//! so that its caller can check a cancel between steps, as between the
//! windows of a scan.

use std::rc::Rc;
use std::sync::Arc;

use datum_arrow::mask_words;

use super::{Aimed, GroupReader, Selection, broken, every_row};
use crate::clause::ClauseTest;
use crate::error::{DATA_CORRUPTED, Error, Result};
use crate::reader::ColumnReader;

/// What a step of [`GroupReader::select`] did, and what the group holds
/// once it is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// Whether the step read a window of a clause column.
    pub read: bool,
    /// Whether the step began a clause column through a reader of every
    /// row, as the pass reads a later column whose rows left run short.
    pub every_row: bool,
    /// What the group holds once the step made it ready; `None` while the
    /// steps go on.
    pub ready: Option<Ready>,
}

/// What a group holds once its steps end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    /// The footer showed, by its statistics or a dictionary, that no row
    /// passes: no data page was read.
    RuledOut,
    /// The pass left no row.
    NoRow,
    /// The rows the selection sets pass every clause.
    Selected,
}

/// The steps over the clauses of the group a reader is aimed at.
pub(super) struct Pass {
    /// The clauses, a column of the reader's and a test made for it, in
    /// the order given, which the skipping keeps.
    clauses: Vec<(usize, Rc<ClauseTest>)>,
    /// The places in `clauses` by column, the order given kept within a
    /// column, so that the pass reads each column once.
    by_column: Vec<usize>,
    next: Next,
}

/// The next step.
enum Next {
    /// The skipping by the footer's statistics, every clause at once.
    Statistics,
    /// The skipping by the dictionary of the clause at this place.
    Dictionary(usize),
    /// The pass over the clause columns; `None` before its first window.
    Pass(Option<Box<Passing>>),
}

/// The pass over the clause columns.
struct Passing {
    /// A bit for each row of the group, cleared for the rows a clause
    /// fails: every row at the start.
    selection: Vec<u64>,
    /// The clauses of the column read, `by_column[first..end]`.
    first: usize,
    end: usize,
    /// The first row of the next window of the column.
    window: usize,
    /// The column's reader, made at its first window and dropped once its
    /// clauses are checked; `every` where it reads every row.
    reader: Option<ColumnReader>,
    every: bool,
    /// Whether a window of the column read so far left a row.
    any: bool,
}

/// The most words of a window, as the reader takes it.
const WINDOW_WORDS: usize = super::MAX_WINDOW / 64;

impl GroupReader {
    /// Aims the reader at the group `group`, to select its rows by the
    /// clauses `clauses`: a column of the reader's, by its number, and a
    /// test made for that column. What it read of the group before is
    /// dropped. The reader keeps its own references to the tests; its
    /// steps, [`GroupReader::select`], make the selection, and no rows can
    /// be asked until they end.
    ///
    /// # Errors
    ///
    /// `XX000` for a group past the file's, a column the reader was not
    /// made with, or windows not of whole words of the mask, a multiple
    /// of 64 rows. A call that fails leaves the reader aimed at no group.
    pub fn start_selecting(
        &mut self,
        group: usize,
        clauses: &[(usize, Rc<ClauseTest>)],
    ) -> Result<()> {
        let rows = self.aim(group)?;
        if !self.window_rows.is_multiple_of(64) {
            return Err(broken("a pass over windows not of whole words"));
        }
        if clauses
            .iter()
            .any(|(column, _)| *column >= self.columns.len())
        {
            return Err(broken("a clause of a column the reader was not made with"));
        }
        let mut by_column: Vec<usize> = (0..clauses.len()).collect();
        by_column.sort_by_key(|&k| clauses[k].0);
        self.aimed = Some(Aimed {
            group,
            rows,
            selection: Selection::Selecting(Box::new(Pass {
                clauses: clauses.to_vec(),
                by_column,
                next: Next::Statistics,
            })),
        });
        Ok(())
    }

    /// Runs the next step over the clauses of the group the reader was
    /// aimed at by [`GroupReader::start_selecting`]: the skipping by the
    /// statistics of every clause's column chunk; or by one clause's
    /// dictionary, which reads a dictionary page where every data page of
    /// the chunk is encoded through it, a step a clause; or one window of
    /// a clause column, read and checked by the column's clauses where it
    /// holds a row left, passed without a read where it holds none. The
    /// first column is read for every row; a later one for the rows the
    /// columns before it left, or, where those run fewer than 32 rows on
    /// average, the `parquet` crate's own threshold for reading a mask,
    /// through a reader of every row for the same windows. The pass ends
    /// at a column that leaves no row, and its selection is frozen at its
    /// end.
    ///
    /// # Errors
    ///
    /// `XX000` for a reader that is not selecting, and for a test of
    /// values its column's do not match; those of
    /// [`ClauseTest::rules_out_group`], of [`ColumnReader::new`] and of
    /// [`ColumnReader::read`];
    /// `XX001` for a window that holds fewer rows than it selects; `54000`
    /// for a group of more than [`super::MAX_GROUP_ROWS`] rows, at its
    /// first window. A call that fails leaves the reader aimed at no group.
    pub fn select(&mut self) -> Result<Step> {
        let result = self.select_step();
        self.failed(result)
    }

    fn select_step(&mut self) -> Result<Step> {
        let GroupReader {
            file,
            columns,
            window_rows,
            aimed,
            ..
        } = self;
        let aimed = aimed
            .as_mut()
            .ok_or_else(|| broken("a reader aimed at no group"))?;
        let Selection::Selecting(pass) = &mut aimed.selection else {
            return Err(broken("a step of a group whose selection is made"));
        };
        let mut step = Step {
            read: false,
            every_row: false,
            ready: None,
        };
        let (group, rows) = (aimed.group, aimed.rows);
        let ended = match &mut pass.next {
            Next::Statistics => {
                let mut out = false;
                for (column, test) in &pass.clauses {
                    if test.rules_out_group(file, &columns[*column], group, false)? {
                        out = true;
                        break;
                    }
                }
                pass.next = if pass.clauses.is_empty() {
                    Next::Pass(None)
                } else {
                    Next::Dictionary(0)
                };
                out.then_some((Ready::RuledOut, Selection::Empty))
            }
            Next::Dictionary(k) => {
                let (column, test) = &pass.clauses[*k];
                let out = test.rules_out_group(file, &columns[*column], group, true)?;
                pass.next = if *k + 1 < pass.clauses.len() {
                    Next::Dictionary(*k + 1)
                } else {
                    Next::Pass(None)
                };
                out.then_some((Ready::RuledOut, Selection::Empty))
            }
            Next::Pass(passing) => {
                if rows == 0 {
                    Some((Ready::NoRow, Selection::Empty))
                } else if pass.by_column.is_empty() {
                    Some((Ready::Selected, Selection::Every(None)))
                } else {
                    let passing = match passing {
                        Some(passing) => passing,
                        unmade => unmade.insert(Box::new(Passing {
                            selection: every_row(rows)?,
                            first: 0,
                            end: column_end(&pass.clauses, &pass.by_column, 0),
                            window: 0,
                            reader: None,
                            every: false,
                            any: false,
                        })),
                    };
                    window_step(
                        &pass.clauses,
                        &pass.by_column,
                        passing,
                        WindowOf {
                            file,
                            columns,
                            group,
                            rows,
                            window_rows: *window_rows,
                        },
                        &mut step,
                    )?
                }
            }
        };
        if let Some((ready, selection)) = ended {
            aimed.selection = selection;
            step.ready = Some(ready);
        }
        Ok(step)
    }

    /// The selection of the group the reader is aimed at, once it is made:
    /// a bit for each row of the group, set for the rows to read, never
    /// written after, until the reader is aimed again; `None` for every
    /// row, where it was aimed with no selection and no clause.
    ///
    /// # Errors
    ///
    /// `XX000` for a reader aimed at no group, one whose steps go on, and
    /// one whose steps ruled the group out or left no row; a refusal
    /// leaves the reader aimed at no group, as any failed call does.
    pub fn selection(&mut self) -> Result<Option<&[u64]>> {
        let refused = match self.aimed.as_ref().map(|aimed| &aimed.selection) {
            None => Some("a reader aimed at no group"),
            Some(Selection::Empty) => Some("the selection of a group with no row selected"),
            Some(Selection::Selecting(_)) => Some("the selection of a group not yet made"),
            Some(Selection::Every(_) | Selection::Mask(_)) => None,
        };
        if let Some(why) = refused {
            self.fail();
            return Err(broken(why));
        }
        Ok(match self.aimed.as_ref().map(|aimed| &aimed.selection) {
            Some(Selection::Mask(mask)) => Some(mask),
            _ => None,
        })
    }
}

/// What a window step reads from.
struct WindowOf<'a> {
    file: &'a crate::file::ParquetFile,
    columns: &'a [crate::column::MappedColumn],
    group: usize,
    rows: usize,
    window_rows: usize,
}

/// The end in `by_column` of the clauses of the column of the clause at
/// `first`.
fn column_end(clauses: &[(usize, Rc<ClauseTest>)], by_column: &[usize], first: usize) -> usize {
    let column = clauses[by_column[first]].0;
    by_column[first..]
        .iter()
        .position(|&k| clauses[k].0 != column)
        .map_or(by_column.len(), |n| first + n)
}

/// One window of the column the pass reads: read and checked where it
/// holds a row left, passed where it holds none. Gives what the group
/// holds where the step ends the pass.
fn window_step(
    clauses: &[(usize, Rc<ClauseTest>)],
    by_column: &[usize],
    passing: &mut Passing,
    of: WindowOf<'_>,
    step: &mut Step,
) -> Result<Option<(Ready, Selection)>> {
    if passing.reader.is_none() {
        // The column begins: a later column whose rows left run short is
        // read through a reader of every row for the same windows.
        let selection = &passing.selection;
        passing.every = passing.first > 0
            && live_rows(selection, of.rows, of.window_rows) < runs(selection, of.rows) * 32;
        step.every_row = passing.every;
        let rows: Arc<[u64]> = if passing.every {
            every_row(of.rows)?.into()
        } else {
            selection.as_slice().into()
        };
        let column = &of.columns[clauses[by_column[passing.first]].0];
        passing.reader = Some(ColumnReader::new(
            of.file,
            column,
            of.group,
            rows,
            of.window_rows,
        )?);
    }
    let every = passing.every;
    let (window, len) = (passing.window, of.window_rows.min(of.rows - passing.window));
    let words = mask_words(len);
    let Some(reader) = passing.reader.as_mut() else {
        return Err(broken("a clause column without its reader"));
    };
    let out = &mut passing.selection[window / 64..window / 64 + words];
    let selected: usize = out.iter().map(|w| w.count_ones() as usize).sum();
    if selected > 0 {
        let mut asked = [0u64; WINDOW_WORDS];
        if every {
            set_first(&mut asked[..words], len);
        } else {
            asked[..words].copy_from_slice(out);
        }
        let read = reader.read(window, len, &asked[..words])?;
        step.read = true;
        // A forward read holds every row of the window the reader selects.
        let count = read.array.len();
        if count != if every { len } else { selected } {
            return Err(Error::new(
                DATA_CORRUPTED,
                "Parquet column holds fewer rows than its group",
            ));
        }
        let mut passed = [0u64; WINDOW_WORDS];
        for &k in &by_column[passing.first..passing.end] {
            clauses[k]
                .1
                .apply(read.array.as_ref(), &mut passed[..words])?;
            if count == len {
                // A window of every row: the bits are the window's own.
                for (o, p) in out.iter_mut().zip(&passed) {
                    *o &= p;
                }
            } else {
                clear_failed(out, &read.rows, &passed);
            }
        }
        passing.any |= out.iter().any(|&w| w != 0);
    }
    passing.window += of.window_rows;
    if passing.window < of.rows {
        return Ok(None);
    }
    // The column ends: its reader dropped, the next column's begun.
    passing.reader = None;
    if !passing.any {
        return Ok(Some((Ready::NoRow, Selection::Empty)));
    }
    if passing.end == by_column.len() {
        let frozen = std::mem::take(&mut passing.selection).into();
        return Ok(Some((Ready::Selected, Selection::Mask(frozen))));
    }
    passing.first = passing.end;
    passing.end = column_end(clauses, by_column, passing.first);
    passing.window = 0;
    passing.any = false;
    Ok(None)
}

/// Sets the first `n` bits of `mask`, of the words they take.
fn set_first(mask: &mut [u64], n: usize) {
    for (w, word) in mask.iter_mut().enumerate() {
        *word = match n - w * 64 {
            64.. => u64::MAX,
            low => (1u64 << low) - 1,
        };
    }
}

/// Clears in `out`, a window's rows, those that `held` holds whose bit in
/// `passed` is clear: `passed` holds a bit for each row held, in their
/// order, as a window's test writes it.
fn clear_failed(out: &mut [u64], held: &[u64], passed: &[u64]) {
    let mut j = 0;
    for (word, &bits) in out.iter_mut().zip(held) {
        let mut bits = bits;
        while bits != 0 {
            if passed[j / 64] >> (j % 64) & 1 == 0 {
                *word &= !(1u64 << bits.trailing_zeros());
            }
            j += 1;
            bits &= bits - 1;
        }
    }
}

/// The runs of a group's selection of `rows` rows, the rows selected and
/// those passed over: one more than the places where a row's bit differs
/// from the one before it.
fn runs(selection: &[u64], rows: usize) -> usize {
    if rows == 0 {
        return 0;
    }
    let mut changes = 0;
    let mut carry = selection[0] & 1;
    for (w, &x) in selection[..mask_words(rows)].iter().enumerate() {
        let mut t = x ^ ((x << 1) | carry);
        if rows - w * 64 < 64 {
            t &= (1u64 << (rows - w * 64)) - 1;
        }
        changes += t.count_ones() as usize;
        carry = x >> 63;
    }
    changes + 1
}

/// The rows of the windows of `window_rows` rows, of a group of `rows`
/// rows, that hold a row of its selection: the rows a column of the pass
/// reads.
fn live_rows(selection: &[u64], rows: usize, window_rows: usize) -> usize {
    (0..rows)
        .step_by(window_rows)
        .map(|window| {
            let len = window_rows.min(rows - window);
            let words = &selection[window / 64..(window + len).div_ceil(64)];
            if words.iter().any(|&w| w != 0) {
                len
            } else {
                0
            }
        })
        .sum()
}

#[cfg(test)]
mod tests;
