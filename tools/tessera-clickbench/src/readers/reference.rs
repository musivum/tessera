//! The reference of the check: every row of the clauses' columns and the
//! wanted ones, by the `parquet` crate's plain reader with no selection,
//! no filter and no group left out, and the clauses tested a row at a
//! time.

use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result};
use arrow_array::ArrayRef;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{ArrowReaderOptions, ParquetRecordBatchReaderBuilder};

use super::{Cell, Cells, Digest, Query, Test};

/// The rows of `groups` of the file at `path` that pass the query's
/// clauses, in the columns `wanted`.
pub fn read(path: &Path, groups: &[usize], query: &Query, wanted: &[String]) -> Result<Digest> {
    // The types of Parquet, not an Arrow schema the file may carry.
    let builder = ParquetRecordBatchReaderBuilder::try_new_with_options(
        File::open(path).with_context(|| format!("cannot open {}", path.display()))?,
        ArrowReaderOptions::new().with_skip_arrow_metadata(true),
    )?;
    let names = wanted
        .iter()
        .map(String::as_str)
        .chain(query.clauses.iter().map(|(column, _)| *column));
    let mask = ProjectionMask::columns(builder.parquet_schema(), names);
    let mut digest = Digest::new(wanted.len());
    for batch in builder
        .with_row_groups(groups.to_vec())
        .with_projection(mask)
        .with_batch_size(8_192)
        .build()?
    {
        let batch = batch?;
        let column = |name: &str| {
            batch
                .column_by_name(name)
                .with_context(|| format!("the file has no column {name}"))
        };
        let mut keep = vec![true; batch.num_rows()];
        for (name, test) in query.clauses {
            let cells = Cells::of(column(name)?)?;
            for (row, keep) in keep.iter_mut().enumerate() {
                *keep = *keep && cells.at(row).is_some_and(|cell| passes(&cell, *test));
            }
        }
        let arrays = wanted
            .iter()
            .map(|name| column(name).cloned())
            .collect::<Result<Vec<ArrayRef>>>()?;
        digest.add(&arrays, Some(&keep))?;
    }
    Ok(digest)
}

/// Whether a value passes; one of another kind than the clause's does not.
fn passes(cell: &Cell<'_>, test: Test) -> bool {
    let holds = |value: &[u8], part: &str| {
        value
            .windows(part.len())
            .any(|window| window == part.as_bytes())
    };
    match (cell, test) {
        (Cell::Integer(value), Test::Eq(side)) => *value == side.into(),
        (Cell::Integer(value), Test::Ne(side)) => *value != side.into(),
        (Cell::Integer(value), Test::Ge(side)) => *value >= side.into(),
        (Cell::Integer(value), Test::Le(side)) => *value <= side.into(),
        (Cell::Bytes(value), Test::NotEmpty) => !value.is_empty(),
        (Cell::Bytes(value), Test::Contains(part)) => holds(value, part),
        (Cell::Bytes(value), Test::Lacks(part)) => !holds(value, part),
        _ => false,
    }
}
