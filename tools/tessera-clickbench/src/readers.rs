//! `cargo clickbench readers`: Tessera's reader of Parquet against the
//! reader of Arrow arrays of the crate it is built on, `parquet`, on the
//! clauses and the columns of seven of ClickBench's queries, with no
//! PostgreSQL. A side gets the file open and its footer parsed, and gives
//! Arrow arrays of the rows that pass.
//!
//! `--check` compares the rows of each side with those of a reference,
//! which reads every column whole, skips nothing and tests the clauses by
//! code of its own.

mod apache;
mod ours;
mod recipe;
mod reference;

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, ensure};
use arrow_array::cast::AsArray;
use arrow_array::{Array, ArrayRef};
use tessera_parquet::ParquetFile;

use crate::queries::Selection;
use crate::table::Values;

/// What a clause asks of a column; a `NULL` passes none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Test {
    Eq(i64),
    Ne(i64),
    Ge(i64),
    Le(i64),
    /// `<> ''`.
    NotEmpty,
    /// `LIKE '%part%'`, by the part.
    Contains(&'static str),
    /// `NOT LIKE '%part%'`.
    Lacks(&'static str),
}

/// The clauses of one of ClickBench's queries and the columns it wants.
#[derive(Debug)]
pub struct Query {
    /// The query's number, from 1.
    pub number: usize,
    pub clauses: &'static [(&'static str, Test)],
    /// The columns wanted; every column of the file where there is none.
    pub wants: &'static [&'static str],
}

/// The queries compared. Q39's dates are the days since 1970 that the file
/// stores, 2013-07-01 and 2013-07-31.
pub const QUERIES: [Query; 7] = [
    Query {
        number: 3,
        clauses: &[],
        wants: &["AdvEngineID", "ResolutionWidth"],
    },
    Query {
        number: 8,
        clauses: &[("AdvEngineID", Test::Ne(0))],
        wants: &["AdvEngineID"],
    },
    Query {
        number: 22,
        clauses: &[
            ("URL", Test::Contains("google")),
            ("SearchPhrase", Test::NotEmpty),
        ],
        wants: &["SearchPhrase", "URL"],
    },
    Query {
        number: 23,
        clauses: &[
            ("Title", Test::Contains("Google")),
            ("URL", Test::Lacks(".google.")),
            ("SearchPhrase", Test::NotEmpty),
        ],
        wants: &["SearchPhrase", "URL", "Title", "UserID"],
    },
    Query {
        number: 24,
        clauses: &[("URL", Test::Contains("google"))],
        wants: &[],
    },
    Query {
        number: 28,
        clauses: &[("URL", Test::NotEmpty)],
        wants: &["CounterID", "URL"],
    },
    Query {
        number: 39,
        clauses: &[
            ("CounterID", Test::Eq(62)),
            ("EventDate", Test::Ge(15_887)),
            ("EventDate", Test::Le(15_917)),
            ("IsRefresh", Test::Eq(0)),
            ("IsLink", Test::Ne(0)),
            ("IsDownload", Test::Eq(0)),
        ],
        wants: &["URL"],
    },
];

/// The column that tells the rows of `hits` apart.
const ROW: &str = "WatchID";

impl Query {
    /// The names of the columns wanted from `file`.
    fn wanted(&self, file: &ParquetFile) -> Vec<String> {
        if !self.wants.is_empty() {
            return self.wants.iter().map(|w| (*w).to_string()).collect();
        }
        let schema = file.metadata().file_metadata().schema_descr();
        (0..schema.num_columns())
            .map(|leaf| schema.column(leaf).name().to_string())
            .collect()
    }
}

/// Takes a batch of the rows that pass: an array for each column wanted.
type Give<'a> = dyn FnMut(&[ArrayRef]) -> Result<()> + 'a;

/// The rows a side gave: how many, and a hash of each column's values in
/// their order, whatever arrays and batches they came in.
#[derive(Debug)]
struct Digest {
    rows: u64,
    columns: Vec<DefaultHasher>,
}

impl Digest {
    fn new(columns: usize) -> Self {
        Digest {
            rows: 0,
            columns: vec![DefaultHasher::new(); columns],
        }
    }

    /// Adds the rows of a batch that `keep` says, every one where there is
    /// no `keep`.
    fn add(&mut self, batch: &[ArrayRef], keep: Option<&[bool]>) -> Result<()> {
        ensure!(
            batch.len() == self.columns.len(),
            "{} arrays for {} columns",
            batch.len(),
            self.columns.len()
        );
        let len = batch.first().map_or(0, |array| array.len());
        for (array, hasher) in batch.iter().zip(&mut self.columns) {
            ensure!(array.len() == len, "arrays of a batch of unlike lengths");
            let cells = Cells::of(array)?;
            for row in (0..len).filter(|&row| keep.is_none_or(|keep| keep[row])) {
                match cells.at(row) {
                    None => hasher.write_u8(0),
                    Some(Cell::Integer(value)) => {
                        hasher.write_u8(1);
                        hasher.write_i128(value);
                    }
                    Some(Cell::Bytes(value)) => {
                        hasher.write_u8(2);
                        hasher.write_usize(value.len());
                        hasher.write(value);
                    }
                }
            }
        }
        self.rows += keep.map_or(len, |keep| keep.iter().filter(|k| **k).count()) as u64;
        Ok(())
    }

    /// An error that names the first of `names` whose values are not those
    /// of `reference`.
    fn same(&self, reference: &Digest, names: &[String]) -> Result<()> {
        ensure!(
            self.rows == reference.rows,
            "{} rows where the reference gives {}",
            self.rows,
            reference.rows
        );
        for ((mine, its), name) in self.columns.iter().zip(&reference.columns).zip(names) {
            ensure!(
                mine.finish() == its.finish(),
                "other values of {name} than the reference's"
            );
        }
        Ok(())
    }
}

/// A value that is not `NULL`.
#[derive(Debug, PartialEq)]
enum Cell<'a> {
    Integer(i128),
    Bytes(&'a [u8]),
}

/// An array of integers or bytes, plain or through a dictionary.
struct Cells<'a> {
    array: &'a dyn Array,
    /// The place in the values of each row's, for a dictionary.
    keys: Option<Vec<usize>>,
    values: Values<'a>,
}

impl<'a> Cells<'a> {
    fn of(array: &'a ArrayRef) -> Result<Self> {
        let array = array.as_ref();
        let (keys, values) = match array.as_any_dictionary_opt() {
            Some(dictionary) if dictionary.values().is_empty() => {
                (Some(vec![0; array.len()]), dictionary.values().as_ref())
            }
            Some(dictionary) => {
                ensure!(
                    dictionary.values().null_count() == 0,
                    "a dictionary that holds a NULL"
                );
                (
                    Some(dictionary.normalized_keys()),
                    dictionary.values().as_ref(),
                )
            }
            None => (None, array),
        };
        Ok(Cells {
            array,
            keys,
            values: Values::of(values, "read")?,
        })
    }

    fn at(&self, row: usize) -> Option<Cell<'_>> {
        if self.array.is_null(row) {
            return None;
        }
        let at = self.keys.as_ref().map_or(row, |keys| keys[row]);
        Some(match self.values.integer(at) {
            Some(value) => Cell::Integer(value),
            None => Cell::Bytes(self.values.bytes(at)),
        })
    }
}

/// The queries `selection` names of those compared; each of them where it
/// names every query.
pub fn chosen(selection: &Selection) -> Result<Vec<&'static Query>> {
    let asked = &selection.0;
    if asked.len() == crate::queries::COUNT {
        return Ok(QUERIES.iter().collect());
    }
    asked
        .iter()
        .map(|number| {
            QUERIES
                .iter()
                .find(|q| q.number == *number)
                .with_context(|| format!("Q{number} is not among the queries compared"))
        })
        .collect()
}

/// Compares the rows each side gives of the file at `path`, in each of the
/// ways it can be set up, with the reference's: for the columns the query
/// wants, as they are counted, and with [`ROW`] beside them, which tells
/// the rows apart.
pub fn check(path: &Path, queries: &[&Query]) -> Result<()> {
    let file = ParquetFile::open(path)?;
    let groups: Vec<usize> = (0..file.groups()).collect();
    for query in queries {
        let start = Instant::now();
        let mut wanted = query.wanted(&file);
        let counted = wanted.len();
        if !wanted.iter().any(|name| name == ROW) {
            wanted.push(ROW.into());
        }
        let reference = reference::read(path, &groups, query, &wanted)?;
        println!(
            "Q{:<3} {:>10} rows by the reference, {:.1} s",
            query.number,
            reference.rows,
            start.elapsed().as_secs_f64()
        );
        let same = |side: &dyn std::fmt::Debug, read: &Side<'_>| -> Result<()> {
            for names in [&wanted[..counted], &wanted] {
                let mut digest = Digest::new(names.len());
                read(names, &mut |batch| digest.add(batch, None))
                    .and_then(|()| digest.same(&reference, names))
                    .with_context(|| format!("Q{}, {side:?}", query.number))?;
            }
            Ok(())
        };
        let columns = ours::as_written(query);
        let by_snap = file.decompressed_by_snap();

        let start = Instant::now();
        let mut sides = Vec::new();
        for order in ours::orders(&columns) {
            let order: Vec<String> = order.iter().map(|c| (*c).to_string()).collect();
            sides.push(("ours, its own decoder", &file, order.clone()));
            sides.push(("ours, snap", &by_snap, order));
        }
        in_threads(&sides, |(side, file, order)| {
            same(&(side, order), &|names, give| {
                ours::Ours::new(file, query, names, order)?.read(&groups, give)?;
                Ok(())
            })
        })?;
        println!(
            "     ours, {} orders by 2 decoders: the same, {:.1} s",
            sides.len() / 2,
            start.elapsed().as_secs_f64()
        );

        let start = Instant::now();
        let mut ways = apache::ways(&columns);
        let mut kinds = Vec::new();
        for at in 0..ways.len() {
            if !kinds.contains(&ways[at].kind) {
                kinds.push(ways[at].kind);
                ways.extend(ways[at].variants());
            }
        }
        in_threads(&ways, |way| {
            same(way, &|names, give| {
                apache::Apache::new(&by_snap, query, names, way)?.read(&groups, give)
            })
        })?;
        println!(
            "     Apache's, {} ways: the same, {:.1} s",
            ways.len(),
            start.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

/// A side, asked for columns by their names.
type Side<'a> = dyn Fn(&[String], &mut Give<'_>) -> Result<()> + 'a;

/// Checks each of `sides`, a few at a time: nothing is counted here.
fn in_threads<T: Sync>(sides: &[T], check: impl Fn(&T) -> Result<()> + Sync) -> Result<()> {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let work = || {
            while let Some(side) = sides.get(next.fetch_add(1, Ordering::Relaxed)) {
                check(side)?;
            }
            Ok(())
        };
        let threads: Vec<_> = (0..8).map(|_| scope.spawn(work)).collect();
        threads
            .into_iter()
            .try_for_each(|thread| thread.join().map_err(|_| anyhow!("a side panicked"))?)
    })
}

#[cfg(test)]
mod tests;
