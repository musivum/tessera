//! Tessera's reader as a side: the clauses checked in windows of 1,024
//! rows, as Tessera's node checks them, then the wanted columns read for
//! the rows left, in windows of 8,192.

use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context, Result};
use datum_arrow::{Comparison, TextBytes, oid};
use parquet::basic::Type as Physical;
use tessera_parquet::{
    ClauseKind, ClauseTest, ColumnReader, ColumnRequest, GroupReader, MappedColumn, ParquetFile,
    Ready, map_column,
};

use super::{Give, Query, Test};

/// The rows of a window of the clauses, as `TESS_MAX_BATCH_ROWS` of the
/// node's asks is a part of.
const CLAUSE_ROWS: usize = 1_024;
/// The rows of a window of the wanted columns, the most of a batch.
const WANTED_ROWS: usize = 8_192;

/// The reader made for a query, before the count.
pub struct Ours {
    file: ParquetFile,
    /// The clauses' columns, in the order the reader checks them.
    columns: Vec<MappedColumn>,
    clauses: Vec<(usize, Rc<ClauseTest>)>,
    wanted: Vec<MappedColumn>,
}

/// The columns of the query's clauses as it writes them, each once.
pub fn as_written(query: &Query) -> Vec<&'static str> {
    let mut columns: Vec<&str> = Vec::new();
    for (column, _) in query.clauses {
        if !columns.contains(column) {
            columns.push(column);
        }
    }
    columns
}

/// Every order of `columns`, that of the query's text first.
pub fn orders<'a>(columns: &[&'a str]) -> Vec<Vec<&'a str>> {
    if columns.is_empty() {
        return vec![Vec::new()];
    }
    let mut orders = Vec::new();
    for (at, first) in columns.iter().enumerate() {
        let rest = [&columns[..at], &columns[at + 1..]].concat();
        for mut order in self::orders(&rest) {
            order.insert(0, first);
            orders.push(order);
        }
    }
    orders
}

impl Ours {
    /// A reader of `wanted` for the rows of `file` that pass the query's
    /// clauses, whose columns it checks in the order of `order`.
    pub fn new(
        file: &ParquetFile,
        query: &Query,
        wanted: &[String],
        order: &[String],
    ) -> Result<Self> {
        let columns = order
            .iter()
            .map(|name| mapped(file, name))
            .collect::<Result<Vec<_>>>()?;
        let clauses = query
            .clauses
            .iter()
            .map(|(name, test)| {
                let column = order
                    .iter()
                    .position(|column| column == name)
                    .with_context(|| format!("an order without {name}"))?;
                Ok((column, Rc::new(clause(&columns[column], *test)?)))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Ours {
            file: file.clone(),
            columns,
            clauses,
            wanted: wanted
                .iter()
                .map(|name| mapped(file, name))
                .collect::<Result<_>>()?,
        })
    }

    /// Gives the rows of `groups` that pass, and returns how many windows of
    /// the clauses' columns it read, which tells one order of them from
    /// another.
    pub fn read(&self, groups: &[usize], give: &mut Give<'_>) -> Result<u64> {
        let mut windows = 0;
        let mut reader = GroupReader::new(&self.file, &self.columns, CLAUSE_ROWS)?;
        for &group in groups {
            reader.start_selecting(group, &self.clauses)?;
            let ready = loop {
                let step = reader.select()?;
                windows += u64::from(step.read);
                if let Some(ready) = step.ready {
                    break ready;
                }
            };
            if ready != Ready::Selected {
                continue;
            }
            let rows = usize::try_from(self.file.group_rows(group).unwrap_or(0))?;
            let selection: Arc<[u64]> = match reader.selection()? {
                Some(mask) => mask.into(),
                None => every(rows),
            };
            let mut columns = self
                .wanted
                .iter()
                .map(|column| {
                    ColumnReader::new(&self.file, column, group, selection.clone(), WANTED_ROWS)
                })
                .collect::<tessera_parquet::Result<Vec<_>>>()?;
            for start in (0..rows).step_by(WANTED_ROWS) {
                let len = WANTED_ROWS.min(rows - start);
                let asked = &selection[start / 64..(start + len).div_ceil(64)];
                if asked.iter().all(|word| *word == 0) {
                    continue;
                }
                let batch = columns
                    .iter_mut()
                    .map(|column| Ok(column.read(start, len, asked)?.array))
                    .collect::<Result<Vec<_>>>()?;
                give(&batch)?;
            }
        }
        Ok(windows)
    }
}

/// The mask of every row of a group of `rows`.
fn every(rows: usize) -> Arc<[u64]> {
    (0..rows.div_ceil(64))
        .map(|word| match rows - word * 64 {
            64.. => u64::MAX,
            left => (1 << left) - 1,
        })
        .collect()
}

/// The column `name` of `file`, its strings not checked as UTF-8. The type
/// of PostgreSQL decides which clauses it takes and nothing of the arrays.
pub fn mapped(file: &ParquetFile, name: &str) -> Result<MappedColumn> {
    let schema = file.metadata().file_metadata().schema_descr();
    let strings = (0..schema.num_columns())
        .map(|leaf| schema.column(leaf))
        .find(|column| column.name() == name)
        .with_context(|| format!("the file has no column {name}"))?
        .physical_type()
        == Physical::BYTE_ARRAY;
    let request = ColumnRequest {
        name,
        type_oid: if strings { oid::TEXT } else { oid::INT8 },
        typmod: -1,
        unit: None,
        utf8: strings.then_some(TextBytes::Trusted),
        server_utf8: true,
    };
    Ok(map_column(file, &request)?)
}

/// The test of a clause on the arrays of `column`.
pub fn clause(column: &MappedColumn, test: Test) -> Result<ClauseTest> {
    let compare = |comparison, value| {
        ClauseTest::new(column, ClauseKind::Compare(comparison), &[Some(value)])
    };
    let like =
        |kind, part| ClauseTest::of_bytes(column, kind, Some(format!("%{part}%").as_bytes()));
    Ok(match test {
        Test::Eq(value) => compare(Comparison::Eq, value),
        Test::Ne(value) => compare(Comparison::Ne, value),
        Test::Ge(value) => compare(Comparison::Ge, value),
        Test::Le(value) => compare(Comparison::Le, value),
        Test::NotEmpty => ClauseTest::of_bytes(column, ClauseKind::BytesNe, Some(b"")),
        Test::Contains(part) => like(ClauseKind::Like, part),
        Test::Lacks(part) => like(ClauseKind::NotLike, part),
    }?)
}
