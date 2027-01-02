//! The short recipe: what a caller of the crate `parquet` writes by
//! itself to read a clause's column once. Each clause's column is read by
//! a plain reader of its own for the rows left so far, and the arrays of a
//! column that is wanted too are kept. Over [`plain`], the crate's own
//! reader, it is public API of Apache's crates alone, and counts as
//! Apache's side.

use anyhow::{Context, Result};
use arrow_array::{Array, ArrayRef, BooleanArray};
use arrow_buffer::{BooleanBuffer, BooleanBufferBuilder};
use arrow_select::concat::concat;
use arrow_select::filter::filter;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{
    ArrowReaderMetadata, ParquetRecordBatchReader, ParquetRecordBatchReaderBuilder, RowSelection,
};
use parquet::file::reader::ChunkReader;

use super::Give;
use super::apache::ClauseColumn;

/// The crate's plain reader of the columns `leaves` of a group, for the
/// rows `left`, every row where there is none.
pub fn plain<R: ChunkReader + 'static>(
    input: R,
    view: &ArrowReaderMetadata,
    group: usize,
    rows: usize,
    leaves: &[usize],
    left: Option<RowSelection>,
) -> Result<ParquetRecordBatchReader> {
    let builder = ParquetRecordBatchReaderBuilder::new_with_metadata(input, view.clone());
    let mask = ProjectionMask::leaves(builder.parquet_schema(), leaves.iter().copied());
    let mut builder = builder
        .with_row_groups(vec![group])
        .with_projection(mask)
        .with_batch_size(rows);
    if let Some(left) = left {
        builder = builder.with_row_selection(left);
    }
    Ok(builder.build()?)
}

/// Gives the rows of a group that pass the clauses of `columns`, checked in
/// their order, in the columns `wanted`, in batches of `rows`. `reader`
/// makes a reader of some columns of the group for the rows left.
pub fn read(
    reader: impl Fn(&[usize], Option<RowSelection>) -> Result<ParquetRecordBatchReader>,
    columns: &[ClauseColumn],
    wanted: &[usize],
    rows: usize,
    give: &mut Give<'_>,
) -> Result<()> {
    // The rows left, and the arrays of them of the columns read so far that
    // are wanted.
    let mut left: Option<RowSelection> = None;
    let mut kept: Vec<(usize, Vec<ArrayRef>)> = Vec::new();
    for column in columns {
        let keep = wanted.contains(&column.leaf);
        let mut arrays = Vec::new();
        let mut passed = BooleanBufferBuilder::new(0);
        for batch in reader(&[column.leaf], left.clone())? {
            let array = batch?.column(0).clone();
            let of_batch = column.passed(array.as_ref())?;
            passed.append_buffer(&of_batch);
            if keep {
                arrays.extend(sift(&[array], &of_batch)?);
            }
        }
        let passed = passed.finish();
        let count = passed.count_set_bits();
        if count == 0 {
            return Ok(());
        }
        if count < passed.len() {
            for (_, arrays) in &mut kept {
                *arrays = sift(arrays, &passed)?;
            }
            let of_left = RowSelection::from_filters(&[BooleanArray::new(passed, None)]);
            left = Some(match left {
                Some(left) => left.and_then(&of_left),
                None => of_left,
            });
        }
        if keep {
            kept.push((column.leaf, arrays));
        }
    }

    // The other columns are read for the rows left, and the arrays kept are
    // cut as their batches are.
    let kept = kept
        .iter()
        .map(|(leaf, arrays)| {
            let arrays: Vec<&dyn Array> = arrays.iter().map(|array| array.as_ref()).collect();
            Ok((*leaf, concat(&arrays)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let of_kept = |leaf: usize| kept.iter().find(|(of, _)| *of == leaf).map(|(_, a)| a);
    let mut others: Vec<usize> = wanted.to_vec();
    others.retain(|leaf| of_kept(*leaf).is_none());
    others.sort_unstable();
    if others.is_empty() {
        let count = kept.first().map_or(0, |(_, array)| array.len());
        for start in (0..count).step_by(rows) {
            let len = rows.min(count - start);
            let cut = wanted.iter().filter_map(|leaf| of_kept(*leaf));
            give(&cut.map(|a| a.slice(start, len)).collect::<Vec<_>>())?;
        }
        return Ok(());
    }
    let mut start = 0;
    for batch in reader(&others, left)? {
        let batch = batch?;
        let cut = wanted.iter().map(|leaf| match of_kept(*leaf) {
            Some(array) => Ok(array.slice(start, batch.num_rows())),
            None => {
                let at = others
                    .binary_search(leaf)
                    .ok()
                    .context("a column not read")?;
                Ok(batch.column(at).clone())
            }
        });
        give(&cut.collect::<Result<Vec<_>>>()?)?;
        start += batch.num_rows();
    }
    Ok(())
}

/// The rows of `arrays`, one after another, whose bit of `passed` is set.
fn sift(arrays: &[ArrayRef], passed: &BooleanBuffer) -> Result<Vec<ArrayRef>> {
    let mut sifted = Vec::with_capacity(arrays.len());
    let mut start = 0;
    for array in arrays {
        let of_array = passed.slice(start, array.len());
        start += array.len();
        match of_array.count_set_bits() {
            0 => {}
            all if all == array.len() => sifted.push(array.clone()),
            _ => sifted.push(filter(array, &BooleanArray::new(of_array, None))?),
        }
    }
    Ok(sifted)
}
