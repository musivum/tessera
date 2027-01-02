//! The reader of Arrow arrays of the crate `parquet` as a side, in each of
//! the ways a caller can set it up for a query.

use std::sync::Arc;

use anyhow::{Context, Result};
use arrow_array::{Array, ArrayRef, BooleanArray, RecordBatch};
use arrow_buffer::{BooleanBuffer, Buffer};
use arrow_schema::{ArrowError, DataType, Field, Schema};
use arrow_select::filter::FilterBuilder;
use parquet::DecodeResult;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{
    ArrowPredicate, ArrowPredicateFn, ArrowReaderBuilder, ArrowReaderMetadata, ArrowReaderOptions,
    ParquetRecordBatchReaderBuilder, RowFilter, RowSelectionPolicy,
};
use parquet::arrow::push_decoder::ParquetPushDecoderBuilder;
use parquet::basic::Type as Physical;
use parquet::file::metadata::{FileMetaData, ParquetMetaData, RowGroupMetaData};
use parquet::file::reader::ChunkReader;
use parquet::schema::types::{SchemaDescriptor, Type};
use serde::{Deserialize, Serialize};
use tessera_parquet::{ClauseTest, MappedColumn, ParquetFile, group_stats};

use super::{Give, Query, ours, recipe};

/// The reader of the crate used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// The plain reader, one for each group.
    Plain,
    /// The plain reader, one for all the groups.
    Whole,
    /// The push decoder, one for each group, with no cache of the clauses'
    /// columns.
    Push,
    /// The push decoder with a cache of no bound.
    PushCached,
    /// The short recipe over the plain reader, [`recipe`].
    Recipe,
}

/// How the rows left are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Policy {
    /// As the crate chooses.
    Auto,
    /// By runs of rows skipped and taken.
    Runs,
    /// By a mask of a bit a row.
    Mask,
}

/// One way to set the crate's reader up for a query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    pub kind: Kind,
    /// The columns of the query's clauses in the order they are checked.
    pub order: Vec<String>,
    /// How many of them are checked before the wanted columns are read; the
    /// clauses of the others are checked on what was read.
    pub before: usize,
    /// The rows of a batch.
    pub rows: usize,
    /// Whether strings are given through the dictionary where every page of
    /// their chunk is encoded through it, or as views everywhere.
    pub dictionary: bool,
    pub policy: Policy,
}

/// The ways crossed for a query whose clauses are over `columns`: the
/// reader, the order of the clauses, how many of them are checked before
/// the read, and the rows of a batch.
pub fn ways(columns: &[&str]) -> Vec<Way> {
    let mut ways = Vec::new();
    for kind in [Kind::Plain, Kind::Push, Kind::PushCached, Kind::Recipe] {
        for order in ours::orders(columns) {
            // All before the read, the first alone, and none, where the
            // order changes nothing.
            let mut befores = vec![order.len()];
            if kind != Kind::Recipe {
                if order.len() > 1 && order[1..].is_sorted_by_key(|c| place(columns, c)) {
                    befores.push(1);
                }
                if !order.is_empty() && order.is_sorted_by_key(|c| place(columns, c)) {
                    befores.push(0);
                }
            }
            for before in befores {
                for rows in [1_024, 8_192] {
                    ways.push(Way {
                        kind,
                        order: order.iter().map(|c| (*c).to_string()).collect(),
                        before,
                        rows,
                        dictionary: true,
                        policy: Policy::Auto,
                    });
                }
            }
        }
    }
    ways
}

fn place(columns: &[&str], column: &str) -> usize {
    columns.iter().position(|c| *c == column).unwrap_or(0)
}

impl Way {
    /// The ways that differ from this one in one of the things not crossed.
    pub fn variants(&self) -> Vec<Way> {
        let mut variants = vec![Way {
            dictionary: false,
            ..self.clone()
        }];
        // The recipe leaves the choice of a mask to the crate.
        if self.kind != Kind::Recipe {
            variants.extend([Policy::Runs, Policy::Mask].map(|policy| Way {
                policy,
                ..self.clone()
            }));
        }
        if self.kind == Kind::Plain {
            // One reader has one schema.
            variants.push(Way {
                kind: Kind::Whole,
                dictionary: false,
                ..self.clone()
            });
        }
        variants
    }
}

/// A column of the clauses, and its clauses.
pub struct ClauseColumn {
    /// The column's place among the file's.
    pub leaf: usize,
    tests: Vec<ClauseTest>,
}

impl ClauseColumn {
    /// A bit for each row of `array`, set where every clause passes.
    pub fn passed(&self, array: &dyn Array) -> Result<BooleanBuffer> {
        let len = array.len();
        let mut passed = vec![u64::MAX; len.div_ceil(64)];
        let mut by_one = vec![0; passed.len()];
        for test in &self.tests {
            test.apply(array, &mut by_one)?;
            for (all, one) in passed.iter_mut().zip(&by_one) {
                *all &= one;
            }
        }
        Ok(BooleanBuffer::new(Buffer::from_vec(passed), 0, len))
    }
}

/// The reader set up in one way for a query, before the count.
pub struct Apache {
    file: ParquetFile,
    way: Way,
    /// Whether the recipe reads the pages Tessera's reader gives.
    own_pages: bool,
    /// The query's clauses as it writes them, for the groups left out.
    clauses: Vec<(MappedColumn, ClauseTest)>,
    /// The clauses by column, in the order of the way.
    columns: Vec<ClauseColumn>,
    /// The wanted columns' places among the file's.
    wanted: Vec<usize>,
    /// What the reader takes of the footer, for each group.
    views: Arc<[ArrowReaderMetadata]>,
}

/// What the crate's reader takes of a file's footer for each group: with
/// strings as views, and through the dictionary where there is one. Made
/// once for every way.
pub struct Views {
    plain: Arc<[ArrowReaderMetadata]>,
    dictionary: Arc<[ArrowReaderMetadata]>,
}

impl Views {
    pub fn of(file: &ParquetFile) -> Result<Self> {
        Ok(Views {
            plain: views(file, false)?.into(),
            dictionary: views(file, true)?.into(),
        })
    }
}

impl Apache {
    /// A reader of `wanted` for the rows of `file`, whose views are `views`,
    /// that pass the query's clauses; if `own_pages`, which the recipe
    /// alone heeds, over the pages Tessera's reader gives.
    pub fn new(
        file: &ParquetFile,
        views: &Views,
        query: &Query,
        wanted: &[String],
        way: &Way,
        own_pages: bool,
    ) -> Result<Self> {
        let clauses = query
            .clauses
            .iter()
            .map(|(name, test)| {
                let column = ours::mapped(file, name)?;
                let test = ours::clause(&column, *test)?;
                Ok((column, test))
            })
            .collect::<Result<Vec<_>>>()?;
        let columns = way
            .order
            .iter()
            .map(|name| {
                let leaf = ours::mapped(file, name)?.leaf();
                let of_column = clauses.iter().filter(|(column, _)| column.leaf() == leaf);
                Ok(ClauseColumn {
                    leaf,
                    tests: of_column.map(|(_, test)| test.clone()).collect(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Apache {
            file: file.clone(),
            way: way.clone(),
            own_pages,
            clauses,
            columns,
            wanted: wanted
                .iter()
                .map(|name| Ok(ours::mapped(file, name)?.leaf()))
                .collect::<Result<_>>()?,
            views: if way.dictionary {
                views.dictionary.clone()
            } else {
                views.plain.clone()
            },
        })
    }

    /// Gives the rows of `groups` that pass.
    pub fn read(&self, groups: &[usize], give: &mut Give<'_>) -> Result<()> {
        let mut left = Vec::with_capacity(groups.len());
        for &group in groups {
            if !self.ruled_out(group)? {
                left.push(group);
            }
        }
        if self.way.kind == Kind::Whole {
            return match left.first() {
                Some(&first) => self.plain(&self.views[first], left, give),
                None => Ok(()),
            };
        }
        for group in left {
            let view = &self.views[group];
            match self.way.kind {
                Kind::Push | Kind::PushCached => self.push(view, group, give)?,
                Kind::Recipe => recipe::read(
                    |leaves, left| {
                        let rows = self.way.rows;
                        if self.own_pages {
                            let mask =
                                ProjectionMask::leaves(view.parquet_schema(), leaves.to_vec());
                            return Ok(self.file.batches(view, group, &mask, left, rows)?);
                        }
                        recipe::plain(self.file.chunks(), view, group, rows, leaves, left)
                    },
                    &self.columns,
                    &self.wanted,
                    self.way.rows,
                    give,
                )?,
                Kind::Plain | Kind::Whole => self.plain(view, vec![group], give)?,
            }
        }
        Ok(())
    }

    /// Whether the footer or a dictionary shows that no row of the group
    /// passes, asked as Tessera's reader asks: of the statistics for every
    /// clause, then of the dictionaries.
    fn ruled_out(&self, group: usize) -> Result<bool> {
        for dictionary in [false, true] {
            for (column, test) in &self.clauses {
                if test.rules_out_group(&self.file, column, group, dictionary)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn plain(
        &self,
        view: &ArrowReaderMetadata,
        groups: Vec<usize>,
        give: &mut Give<'_>,
    ) -> Result<()> {
        let builder =
            ParquetRecordBatchReaderBuilder::new_with_metadata(self.file.chunks(), view.clone());
        for batch in self.set_up(builder, groups).build()? {
            self.finish(&batch?, give)?;
        }
        Ok(())
    }

    fn push(&self, view: &ArrowReaderMetadata, group: usize, give: &mut Give<'_>) -> Result<()> {
        let cache = match self.way.kind {
            Kind::PushCached => usize::MAX,
            _ => 0,
        };
        let builder = ParquetPushDecoderBuilder::new_with_metadata(view.clone());
        let mut decoder = self
            .set_up(builder, vec![group])
            .with_max_predicate_cache_size(cache)
            .build()?;
        let input = self.file.chunks();
        loop {
            match decoder.try_decode()? {
                DecodeResult::NeedsData(ranges) => {
                    let bytes = ranges
                        .iter()
                        .map(|range| {
                            input.get_bytes(range.start, usize::try_from(range.end - range.start)?)
                        })
                        .collect::<Result<_, _>>()?;
                    decoder.push_ranges(ranges, bytes)?;
                }
                DecodeResult::Data(batch) => self.finish(&batch, give)?,
                DecodeResult::Finished => return Ok(()),
            }
        }
    }

    /// The columns read after the clauses checked before the read, in the
    /// file's order.
    fn read_columns(&self) -> Vec<usize> {
        let after = self.columns[self.way.before..].iter().map(|c| c.leaf);
        let mut leaves: Vec<usize> = self.wanted.iter().copied().chain(after).collect();
        leaves.sort_unstable();
        leaves.dedup();
        leaves
    }

    fn set_up<T>(
        &self,
        builder: ArrowReaderBuilder<T>,
        groups: Vec<usize>,
    ) -> ArrowReaderBuilder<T> {
        let schema = builder.parquet_schema();
        let read = ProjectionMask::leaves(schema, self.read_columns());
        let filter = self.columns[..self.way.before]
            .iter()
            .map(|column| {
                let mask = ProjectionMask::leaves(schema, [column.leaf]);
                let column = ClauseColumn {
                    leaf: column.leaf,
                    tests: column.tests.clone(),
                };
                let test = move |batch: RecordBatch| {
                    let passed = column
                        .passed(batch.column(0).as_ref())
                        .map_err(|e| ArrowError::ExternalError(e.into()))?;
                    Ok(BooleanArray::new(passed, None))
                };
                Box::new(ArrowPredicateFn::new(mask, test)) as Box<dyn ArrowPredicate>
            })
            .collect::<Vec<_>>();
        let builder = builder
            .with_row_groups(groups)
            .with_projection(read)
            .with_batch_size(self.way.rows)
            .with_row_selection_policy(match self.way.policy {
                Policy::Auto => RowSelectionPolicy::default(),
                Policy::Runs => RowSelectionPolicy::Selectors,
                Policy::Mask => RowSelectionPolicy::Mask,
            });
        if filter.is_empty() {
            builder
        } else {
            builder.with_row_filter(RowFilter::new(filter))
        }
    }

    /// Checks the clauses left for after the read and gives the rows that
    /// pass.
    fn finish(&self, batch: &RecordBatch, give: &mut Give<'_>) -> Result<()> {
        let read = self.read_columns();
        let column = |leaf: usize| -> Result<&ArrayRef> {
            let at = read
                .binary_search(&leaf)
                .ok()
                .context("a column not read")?;
            Ok(batch.column(at))
        };
        let mut passed: Option<BooleanBuffer> = None;
        for after in &self.columns[self.way.before..] {
            let one = after.passed(column(after.leaf)?.as_ref())?;
            passed = Some(match passed {
                Some(all) => &all & &one,
                None => one,
            });
        }
        let wanted = self.wanted.iter().map(|leaf| column(*leaf));
        let Some(passed) = passed else {
            return give(
                &wanted
                    .map(|array| array.cloned())
                    .collect::<Result<Vec<_>>>()?,
            );
        };
        let passed = FilterBuilder::new(&BooleanArray::new(passed, None))
            .optimize()
            .build();
        if passed.count() == 0 {
            return Ok(());
        }
        give(
            &wanted
                .map(|array| Ok(passed.filter(array?.as_ref())?))
                .collect::<Result<Vec<_>>>()?,
        )
    }
}

/// What the crate's reader takes of the footer, for each group of `file`:
/// every string without its mark as text, so that no side checks UTF-8,
/// and given as Tessera's reader gives it, as views, or through the
/// dictionary where there is one, if `dictionary`.
fn views(file: &ParquetFile, dictionary: bool) -> Result<Vec<ArrowReaderMetadata>> {
    let metadata = unmarked(file.metadata())?;
    let plain = ArrowReaderMetadata::try_new(
        metadata.clone(),
        ArrowReaderOptions::new().with_skip_arrow_metadata(true),
    )?;
    let strings = plain
        .schema()
        .fields()
        .iter()
        .map(|field| match field.data_type() {
            DataType::Binary => Ok(Some(ours::mapped(file, field.name())?)),
            _ => Ok(None),
        })
        .collect::<Result<Vec<_>>>()?;
    (0..file.groups())
        .map(|group| {
            let fields = plain.schema().fields().iter().zip(&strings);
            let fields = fields.map(|(field, string)| match string {
                None => field.as_ref().clone(),
                Some(column) => {
                    let through = dictionary && group_stats(file, column, group).dictionary_only;
                    let asked = if through {
                        DataType::Dictionary(DataType::Int32.into(), DataType::LargeBinary.into())
                    } else {
                        DataType::BinaryView
                    };
                    Field::new(field.name(), asked, field.is_nullable())
                }
            });
            let options = ArrowReaderOptions::new()
                .with_skip_arrow_metadata(true)
                .with_schema(Arc::new(Schema::new(fields.collect::<Vec<_>>())));
            Ok(ArrowReaderMetadata::try_new(metadata.clone(), options)?)
        })
        .collect()
}

/// The footer with each column of bytes unmarked.
fn unmarked(metadata: &ParquetMetaData) -> Result<Arc<ParquetMetaData>> {
    let of_file = metadata.file_metadata();
    let fields = of_file
        .schema_descr()
        .root_schema()
        .get_fields()
        .iter()
        .map(|field| {
            if !field.is_primitive() || field.get_physical_type() != Physical::BYTE_ARRAY {
                return Ok(field.clone());
            }
            let info = field.get_basic_info();
            Ok(Arc::new(
                Type::primitive_type_builder(info.name(), Physical::BYTE_ARRAY)
                    .with_repetition(info.repetition())
                    .build()?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let root = Type::group_type_builder("schema")
        .with_fields(fields)
        .build()?;
    let schema = Arc::new(SchemaDescriptor::new(Arc::new(root)));
    let groups = metadata
        .row_groups()
        .iter()
        .map(|group| {
            Ok(RowGroupMetaData::builder(schema.clone())
                .set_num_rows(group.num_rows())
                .set_total_byte_size(group.total_byte_size())
                .set_column_metadata(group.columns().to_vec())
                .build()?)
        })
        .collect::<Result<Vec<_>>>()?;
    let file = FileMetaData::new(
        of_file.version(),
        of_file.num_rows(),
        of_file.created_by().map(str::to_owned),
        None,
        schema,
        of_file.column_orders().cloned(),
    );
    Ok(Arc::new(ParquetMetaData::new(file, groups)))
}
