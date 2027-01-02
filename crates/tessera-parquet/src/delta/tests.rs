use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use bytes::Bytes;
use parquet::basic::{Encoding, Repetition};
use parquet::column::page::{Page, PageMetadata, PageReader};
use parquet::column::reader::{ColumnReaderImpl, get_column_reader, get_typed_column_reader};
use parquet::data_type::{DataType, Int32Type, Int64Type};
use parquet::errors::Result;
use parquet::schema::types::{ColumnDescriptor, ColumnPath, Type};
use proptest::prelude::*;

use super::*;

/// [`encoded`] with its last miniblock padded, as the format has it.
pub(crate) fn stream(values: &[i64], narrow: bool, miniblocks: usize, size: usize) -> Vec<u8> {
    encoded(values, narrow, miniblocks, size, true)
}

/// The stream of `values` by the format's words, in blocks of
/// `miniblocks` miniblocks of `size` deltas. The widths of the miniblocks
/// that hold no deltas are of no meaning, and those of any value here. The
/// crate reads a last miniblock not `padded` to its size too.
fn encoded(values: &[i64], narrow: bool, miniblocks: usize, size: usize, padded: bool) -> Vec<u8> {
    let zigzag = |out: &mut Vec<u8>, v: i64| put_varint(out, (v << 1 ^ v >> 63) as usize);
    let mut out = Vec::new();
    for count in [size * miniblocks, miniblocks, values.len()] {
        put_varint(&mut out, count);
    }
    zigzag(&mut out, values.first().copied().unwrap_or(0));
    let deltas: Vec<i64> = values
        .windows(2)
        .map(|v| {
            if narrow {
                i64::from((v[1] as i32).wrapping_sub(v[0] as i32))
            } else {
                v[1].wrapping_sub(v[0])
            }
        })
        .collect();
    let mut end = out.len();
    for block in deltas.chunks(size * miniblocks) {
        let least = *block.iter().min().unwrap();
        zigzag(&mut out, least);
        let widths = out.len();
        out.resize(widths + miniblocks, 0xff);
        for (i, miniblock) in block.chunks(size).enumerate() {
            let stored = |delta: i64| delta.wrapping_sub(least) as u64;
            let width = miniblock
                .iter()
                .map(|&d| u64::BITS - stored(d).leading_zeros())
                .max()
                .unwrap() as usize;
            out[widths + i] = width as u8;
            let start = out.len();
            end = start + (miniblock.len() * width).div_ceil(8);
            out.resize(start + size / 8 * width, 0);
            for (n, &delta) in miniblock.iter().enumerate() {
                for bit in 0..width {
                    let at = n * width + bit;
                    out[start + at / 8] |= ((stored(delta) >> bit & 1) as u8) << (at % 8);
                }
            }
        }
    }
    if !padded {
        out.truncate(end);
    }
    out
}

/// A page of a chunk alone.
pub(crate) struct One(pub(crate) Option<Page>);

impl One {
    /// A page of `stream` alone, of a column without `NULL`s.
    fn of(stream: Vec<u8>, count: usize) -> Self {
        One(Some(Page::DataPage {
            buf: Bytes::from(stream),
            num_values: count as u32,
            encoding: Encoding::DELTA_BINARY_PACKED,
            def_level_encoding: Encoding::RLE,
            rep_level_encoding: Encoding::RLE,
            statistics: None,
        }))
    }
}

impl Iterator for One {
    type Item = Result<Page>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.take().map(Ok)
    }
}

impl PageReader for One {
    fn get_next_page(&mut self) -> Result<Option<Page>> {
        Ok(self.0.take())
    }

    fn peek_next_page(&mut self) -> Result<Option<PageMetadata>> {
        Ok(self.0.as_ref().map(|page| PageMetadata {
            num_rows: None,
            num_levels: Some(page.num_values() as usize),
            is_dict: false,
        }))
    }

    fn skip_next_page(&mut self) -> Result<()> {
        self.0 = None;
        Ok(())
    }
}

/// The crate's reader of a column of `pages`, with `NULL`s or not.
pub(crate) fn column<T: DataType>(
    pages: Box<dyn PageReader>,
    nullable: bool,
) -> ColumnReaderImpl<T> {
    let physical = T::get_physical_type();
    let column = Type::primitive_type_builder("v", physical)
        .with_repetition(if nullable {
            Repetition::OPTIONAL
        } else {
            Repetition::REQUIRED
        })
        .build()
        .unwrap();
    let path = ColumnPath::from("v");
    let descr = ColumnDescriptor::new(Arc::new(column), nullable.into(), 0, path);
    get_typed_column_reader(get_column_reader(Arc::new(descr), pages))
}

/// The rows of the runs of `runs` read, each run skipping rows and then
/// reading some, by the crate from a page of `count` values, with the
/// value of each; the rows before the first error, and whether it came.
fn read<T: DataType<T: Into<i64>>>(
    stream: Vec<u8>,
    count: usize,
    runs: &[(usize, usize)],
) -> (Vec<(usize, i64)>, bool) {
    let mut out = Vec::new();
    let done = panic::catch_unwind(AssertUnwindSafe(|| -> Result<()> {
        let mut reader = column::<T>(Box::new(One::of(stream, count)), false);
        let mut row = 0;
        for &(skip, take) in runs {
            row += reader.skip_records(skip)?;
            let mut values = Vec::new();
            reader.read_records(take, None, None, &mut values)?;
            for value in values {
                out.push((row, value.into()));
                row += 1;
            }
        }
        Ok(())
    }));
    (out, !matches!(done, Ok(Ok(()))))
}

fn read_as(
    narrow: bool,
    stream: Vec<u8>,
    count: usize,
    runs: &[(usize, usize)],
) -> (Vec<(usize, i64)>, bool) {
    if narrow {
        read::<Int32Type>(stream, count, runs)
    } else {
        read::<Int64Type>(stream, count, runs)
    }
}

/// Values of stretches, each of one step from value to value or of steps
/// of any size up to one, so that miniblocks of width 0 and of any other
/// lie side by side; of 32 bits when `narrow`.
fn values() -> impl Strategy<Value = (bool, Vec<i64>)> {
    let step = prop_oneof![
        Just(0),
        -100i64..100,
        any::<i32>().prop_map(i64::from),
        any::<i64>(),
    ];
    let stretch = (step, any::<bool>(), any::<u64>(), 1usize..700);
    (any::<bool>(), prop::collection::vec(stretch, 1..5)).prop_map(|(narrow, stretches)| {
        let mut out = Vec::new();
        let mut value = 0i64;
        for (step, even, seed, len) in stretches {
            let mut random = seed | 1;
            for _ in 0..len {
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                let step = if even {
                    step
                } else {
                    (random as i64).checked_rem(step).unwrap_or(0)
                };
                value = value.wrapping_add(step);
                if narrow {
                    value = i64::from(value as i32);
                }
                out.push(value);
            }
        }
        (narrow, out)
    })
}

/// The blocks a stream may have: the count of miniblocks and their size.
fn blocks() -> impl Strategy<Value = (usize, usize)> {
    prop::sample::select(vec![
        (4, 32),
        (4, 64),
        (2, 64),
        (1, 128),
        (4, 96),
        (4, 160),
        (2, 192),
        (8, 256),
        (1, 2_048),
    ])
}

fn runs() -> impl Strategy<Value = Vec<(usize, usize)>> {
    prop::collection::vec((0usize..400, 0usize..80), 1..30)
}

proptest! {
    /// Any runs of rows skipped and read give the values written, of any
    /// stream the format allows, one of more values than its page holds
    /// among them, and of one whose last miniblock is not padded.
    #[test]
    fn values_are_skipped_and_read(
        (narrow, values) in values(),
        (miniblocks, size) in blocks(),
        runs in runs(),
        cut in 0usize..200,
        padded in any::<bool>(),
    ) {
        let count = values.len().saturating_sub(cut);
        let written = encoded(&values, narrow, miniblocks, size, padded);
        // The crate skips every stream of 64 bits as it is.
        let laid = narrow.then(|| skippable(&written, 0, count)).flatten();
        if let Some(laid) = &laid {
            prop_assert!(laid.len() <= written.len() + 40 + 30 * count.div_ceil(BLOCK));
        }
        let (rows, failed) = read_as(narrow, laid.unwrap_or(written), count, &runs);
        prop_assert!(!failed);
        let mut asked = Vec::new();
        let mut row = 0;
        for (skip, take) in runs {
            row += skip;
            asked.extend((row..row + take).take_while(|&row| row < count));
            row += take;
        }
        let expected: Vec<_> = asked.into_iter().map(|row| (row, values[row])).collect();
        prop_assert_eq!(rows, expected);
    }

    /// Of a damaged stream each value read is the one the crate reads of
    /// it as it is, and no value it cannot read is given.
    #[test]
    fn a_damaged_stream_gives_no_other_values(
        (narrow, values) in values(),
        (miniblocks, size) in blocks(),
        runs in runs(),
        len in 0.0f64..2.0,
        damage in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..3),
        near in any::<bool>(),
    ) {
        let mut damaged = stream(&values, narrow, miniblocks, size);
        damaged.truncate((len * damaged.len() as f64) as usize);
        // Half of the damage falls on the header and the first block's.
        let reach = if near { damaged.len().min(24) } else { damaged.len() };
        if reach > 0 {
            for (at, byte) in damage {
                damaged[at.index(reach)] = byte;
            }
        }
        let count = values.len();
        let one_by_one = vec![(0, 1); count];
        let (whole, _) = read_as(narrow, damaged.clone(), count, &one_by_one);
        let laid = narrow.then(|| skippable(&damaged, 0, count)).flatten();
        let laid = laid.unwrap_or(damaged);
        let (rows, _) = read_as(narrow, laid, count, &runs);
        for (row, value) in rows {
            prop_assert_eq!(whole.get(row), Some(&(row, value)));
        }
    }
}

/// The streams the crate skips are handed over as they are, where a large
/// least delta has no miniblock of width 0 that holds deltas too, and of
/// one step, one laid out is one the crate refuses.
#[test]
fn a_stream_the_crate_skips_is_left() {
    let rough: Vec<i64> = (0..300).map(|i| i * i * 40_503 % (1 << 31)).collect();
    for size in [32, 64, 256] {
        assert_eq!(skippable(&stream(&rough, true, 4, size), 0, 300), None);
    }
    // One step, of which a miniblock's sum reaches 2^31 or not, or passes
    // -2^31 or not: the crate skips a whole miniblock or refuses it.
    for (size, step) in [(32, 1i64 << 26), (64, 1 << 25), (256, 1 << 23)] {
        for (step, left) in [
            (step - 1, true),
            (step, false),
            (-step, true),
            (-step - 1, false),
        ] {
            let values: Vec<i64> = (0..300).map(|i| i64::from((i * step) as i32)).collect();
            let written = stream(&values, true, 4, size);
            let laid = skippable(&written, 0, 300);
            assert_eq!(laid.is_none(), left, "{size} of {step}");
            let (_, refused) = read::<Int32Type>(written, 300, &[(size + 1, 1)]);
            assert_eq!(refused, !left, "{size} of {step}");
        }
    }
    // Miniblocks without deltas, whose widths a writer may leave 0.
    let mut few = stream(&[0, 70_000_000, 140_000_001], true, 4, 32);
    let widths = few.iter().position(|&byte| byte == 0xff).unwrap();
    few[widths..widths + 3].fill(0);
    assert_eq!(skippable(&few, 0, 3), None);
}

/// Headers the crate refuses are left for it to refuse, and one of a
/// block of more deltas than any page holds is read.
#[test]
fn a_header_is_read_or_left() {
    let head = |counts: [usize; 3]| {
        let mut out = Vec::new();
        for count in counts {
            put_varint(&mut out, count);
        }
        out.push(14);
        out
    };
    for counts in [
        [0, 1, 1],
        [128, 0, 1],
        [96, 1, 1],
        [1_280, 39, 1],
        [128, 8, 1],
        [usize::MAX - 127, 1, 1],
    ] {
        assert_eq!(skippable(&head(counts), 0, 1), None, "{counts:?}");
    }
    assert_eq!(skippable(&[], 0, 1), None);
    assert_eq!(skippable(&[0x80; 12], 0, 1), None);
    // One value and no block: nothing to refuse.
    assert_eq!(skippable(&head([128, 1, 1]), 0, 1), None);
    // Two values, 7 and 9, in a block of 2^62 deltas of width 0.
    let mut large = head([1 << 62, 1, 2]);
    large.extend([4, 0]);
    let laid = skippable(&large, 0, 2).unwrap();
    assert_eq!(read::<Int32Type>(laid, 2, &[(1, 1)]), (vec![(1, 9)], false));
    // As many blocks as the page's values need, however many the stream
    // says it holds and has. The step, 2^24, passes 32 bits over the 128
    // deltas of a miniblock and not over 64.
    let mut many = head([128, 1, 1 << 62]);
    many.extend([0x80, 0x80, 0x80, 0x10, 0].repeat(1_000));
    let mut few = head([128, 2, 130]);
    few.extend([0x80, 0x80, 0x80, 0x10, 0, 0].repeat(2));
    assert_eq!(skippable(&many, 0, 130), Some(few));
}

/// A number of 64 bits is read, and one of more is left for the crate to
/// refuse, in the header and in a block after one laid out.
#[test]
fn a_number_past_64_bits_is_refused() {
    let most = [&[0x80; 9][..], &[1]].concat();
    assert_eq!(varint(&mut &most[..]), Some((i64::MIN, &most[..])));
    // 300 values of a step the crate refuses to skip, in two blocks.
    let values: Vec<i64> = (0..300).map(|i: i32| i64::from(i << 26)).collect();
    let written = stream(&values, true, 4, 64);
    // The count of the values and the second block's least delta, each
    // written in ten bytes.
    for short in [&[0xac, 0x02][..], &[0x80, 0x80, 0x80, 0x40]] {
        let at = written.windows(short.len()).rposition(|w| w == short);
        let at = at.unwrap();
        for (tenth, refused) in [(0, false), (2, true)] {
            let mut long = short.to_vec();
            long[short.len() - 1] |= 0x80;
            long.resize(9, 0x80);
            long.push(tenth);
            let mut page = written.clone();
            page.splice(at..at + short.len(), long);
            let laid = skippable(&page, 0, 300);
            assert_eq!(laid.is_none(), refused && at < 8, "{tenth} at {at}");
            let laid = laid.unwrap_or_else(|| page.clone());
            let (_, error) = read::<Int32Type>(laid, 300, &[(299, 1)]);
            assert_eq!(error, refused, "{tenth} at {at}");
            let (_, error) = read::<Int32Type>(page, 300, &[(0, 300)]);
            assert_eq!(error, refused, "{tenth} at {at}, no row skipped");
        }
    }
}
