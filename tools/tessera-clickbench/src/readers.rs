//! `cargo clickbench readers`: Tessera's reader of Parquet against the
//! reader of Arrow arrays of the crate it is built on, `parquet`, on the
//! clauses and the columns of seven of ClickBench's queries, with no
//! PostgreSQL. A side gets the file open and its footer parsed, and gives
//! Arrow arrays of the rows that pass.
//!
//! Before any count the rows of each side are compared with those of a
//! reference, which reads every column whole, skips nothing and tests the
//! clauses by code of its own.

mod apache;
mod count;
mod ours;
mod pilot;
mod recipe;
mod reference;
mod run;
mod usage;
mod verdict;

pub use run::{count, finalists, mixed, pilot, report, work};

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, ensure};
use arrow_array::cast::AsArray;
use arrow_array::{Array, ArrayRef};
use serde::{Deserialize, Serialize};
use tessera_parquet::ParquetFile;

use self::count::{Files, Side};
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
    asked.iter().map(|number| query(*number)).collect()
}

/// The query `number` of those compared.
fn query(number: usize) -> Result<&'static Query> {
    QUERIES
        .iter()
        .find(|query| query.number == number)
        .with_context(|| format!("Q{number} is not among the queries compared"))
}

/// The sides chosen for a query.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Chosen {
    query: usize,
    sides: Vec<Side>,
}

/// Every side of a query: Tessera's reader by both decoders in each order
/// of the clauses, and Apache's in each of the ways crossed and in what the
/// first of each kind varies; each of the recipe over Tessera's pages too.
fn sides(query: &Query) -> Vec<Side> {
    let columns = ours::as_written(query);
    let mut sides = Vec::new();
    for order in ours::orders(&columns) {
        let order: Vec<String> = order.iter().map(|c| (*c).to_string()).collect();
        sides.extend([false, true].map(|snap| Side::Ours {
            snap,
            order: order.clone(),
        }));
    }
    let ways = apache::ways(&columns);
    let mut kinds = Vec::new();
    for way in &ways {
        if !kinds.contains(&way.kind) {
            kinds.push(way.kind);
            sides.extend(way.variants().into_iter().map(Side::Apache));
        }
    }
    sides.extend(ways.into_iter().map(Side::Apache));
    let mixed: Vec<Side> = sides
        .iter()
        .filter_map(|side| match side {
            Side::Apache(way) if way.kind == apache::Kind::Recipe => Some(way.clone()),
            _ => None,
        })
        .map(Side::Mixed)
        .collect();
    sides.extend(mixed);
    sides
}

/// Compares the rows every side gives of the sample of groups of the file
/// at `path`, the whole of a small one, with the reference's.
pub fn check(path: &Path, queries: &[&Query]) -> Result<()> {
    let groups = pilot::sample(&ParquetFile::open(path)?)?;
    println!("the groups {groups:?}");
    for query in queries {
        compare(path, &groups, query, &sides(query))?;
    }
    Ok(())
}

/// Compares the rows `sides` give of `groups` with the reference's: for the
/// columns the query wants, as they are counted, and with [`ROW`] beside
/// them, which tells the rows apart.
fn compare(path: &Path, groups: &[usize], query: &Query, sides: &[Side]) -> Result<()> {
    let start = Instant::now();
    let files = Files::open(path, sides)?;
    let mut wanted = query.wanted(&files.own);
    let counted = wanted.len();
    if !wanted.iter().any(|name| name == ROW) {
        wanted.push(ROW.into());
    }
    let reference = reference::read(path, groups, query, &wanted)?;
    in_threads(sides, |side| {
        for names in [&wanted[..counted], &wanted] {
            let mut digest = Digest::new(names.len());
            files
                .read(side, query, names, groups, &mut |batch| {
                    digest.add(batch, None)
                })
                .and_then(|()| digest.same(&reference, names))
                .with_context(|| format!("Q{}, {side:?}", query.number))?;
        }
        Ok(())
    })?;
    println!(
        "Q{:<3} {:>10} rows, the same by {} sides, {:.1} s",
        query.number,
        reference.rows,
        sides.len(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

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
