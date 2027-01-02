//! Pages of 32-bit integers whose values the `parquet` crate refuses to
//! skip, laid out again so that it skips them.
//!
//! The encoding `DELTA_BINARY_PACKED` keeps the difference of each value
//! from the one before it, its delta, in blocks of one count of deltas,
//! each cut into miniblocks of one count:
//!
//! ```text
//! stream  | block's deltas | block's miniblocks | values | first value |
//!         | block | block | ...
//! block   | least delta | a width for each miniblock | miniblocks' bits |
//! ```
//!
//! A miniblock keeps each of its deltas, less the block's least one, in as
//! many bits as its width says. The crate reads any such stream, but of a
//! 32-bit column it skips no values in a miniblock of width 0, whose
//! deltas are all the least one, where that delta times the count skipped
//! passes 32 bits.
//!
//! [`skippable`] writes such a stream in blocks of 128 deltas and
//! miniblocks of 32 or 64, whatever the stream's own hold: DuckDB's hold
//! 256. A miniblock of 256 deltas holds the bits of four of 64 at the same
//! width, one after the other, so the bits are copied and only the blocks'
//! headers are made. A miniblock the crate refuses is given the width 1
//! and bits of zeros, which the crate adds a delta at a time.

/// The deltas of a block [`skippable`] writes: a divisor of every
/// stream's block, as the format has it.
const BLOCK: usize = 128;

/// `page`, a page of a 32-bit column whose values follow its first
/// `levels` bytes, laid out so that the `parquet` crate skips them; `None`
/// where it skips them as they are, and where the values' header is none
/// the crate reads, which it then says. A page may be laid out that the
/// crate would skip, where a miniblock is not full or its count is no
/// power of two; one that it refuses always is. `most` is the most values
/// the page holds, whatever it says itself.
///
/// The result gives each value `page` gives, and ends in an error of the
/// crate's where `page` does. It is longer than `page` by a few bytes and
/// 30 for every 128 of `most` values, under two bits a value.
pub(crate) fn skippable(page: &[u8], levels: usize, most: usize) -> Option<Vec<u8>> {
    let (levels, mut rest) = page.split_at_checked(levels)?;
    let mut count = || usize::try_from(varint(&mut rest)?.0).ok();
    let (block, miniblocks, values) = (count()?, count()?, count()?.min(most));
    let (_, first) = varint(&mut rest)?;
    let size = block.checked_div(miniblocks)?;
    if size == 0 || block % BLOCK != 0 || block % miniblocks != 0 || size % 32 != 0 {
        return None;
    }
    let blocks = Blocks {
        rest,
        miniblocks,
        size,
        left: values.saturating_sub(1),
    };
    // The deltas of a miniblock written: 64 take half the headers of 32.
    let unit = if size.is_multiple_of(64) { 64 } else { 32 };
    // Half of the least delta's zigzag is the delta, or one less than its
    // size below zero: it reaches the limit where the delta times the
    // miniblock's count passes 32 bits.
    let refused =
        |width: u8, least: u64, count: usize| width == 0 && least / 2 >= (1 << 31) / count as u64;
    let refuses = |b: Block<'_>| b.widths.iter().any(|&width| refused(width, b.least, size));
    if !blocks.clone().any(refuses) {
        return None;
    }
    let mut out = Vec::with_capacity(page.len());
    out.extend_from_slice(levels);
    for count in [BLOCK, BLOCK / unit, values] {
        put_varint(&mut out, count);
    }
    out.extend_from_slice(first);
    for block in blocks {
        let mut bits = block.bits;
        let units = block.deltas.div_ceil(unit);
        for start in (0..units).step_by(BLOCK / unit) {
            out.extend_from_slice(block.least_bytes);
            let widths = out.len();
            out.resize(widths + BLOCK / unit, 0);
            for i in start..units.min(start + BLOCK / unit) {
                let width = block.widths[i * unit / size];
                if refused(width, block.least, unit) {
                    out[widths + i - start] = 1;
                    out.resize(out.len() + unit / 8, 0);
                    continue;
                }
                out[widths + i - start] = width;
                let len = unit / 8 * usize::from(width);
                let Some((these, after)) = bits.split_at_checked(len) else {
                    // A page cut short: nothing may follow its last bits,
                    // so that the crate finds the cut.
                    out.extend_from_slice(bits);
                    return Some(out);
                };
                out.extend_from_slice(these);
                bits = after;
            }
        }
    }
    Some(out)
}

/// The blocks of a stream from `rest` on, for the `left` deltas they
/// hold, up to the first whose header is cut short.
#[derive(Clone)]
struct Blocks<'a> {
    rest: &'a [u8],
    miniblocks: usize,
    /// The deltas of a miniblock.
    size: usize,
    left: usize,
}

struct Block<'a> {
    /// The least delta in zigzag: 0, -1, 1, -2, 2 as 0 to 4.
    least: u64,
    /// The bytes the stream holds it in.
    least_bytes: &'a [u8],
    /// The deltas the block holds, fewer than its size in the last one.
    deltas: usize,
    /// The widths of the miniblocks that hold deltas; those of the others
    /// may be of any value, and have no bits.
    widths: &'a [u8],
    /// The miniblocks' bits, fewer than the widths say in a page cut
    /// short.
    bits: &'a [u8],
}

impl<'a> Iterator for Blocks<'a> {
    type Item = Block<'a>;

    fn next(&mut self) -> Option<Block<'a>> {
        if self.left == 0 {
            return None;
        }
        let (least, least_bytes) = varint(&mut self.rest)?;
        let (widths, rest) = self.rest.split_at_checked(self.miniblocks)?;
        let deltas = self.left.min(self.size * self.miniblocks);
        let widths = &widths[..deltas.div_ceil(self.size)];
        // The size may be of any value in a damaged page.
        let len = widths.iter().fold(0usize, |len, &width| {
            len.saturating_add((self.size / 8).saturating_mul(usize::from(width)))
        });
        let (bits, rest) = rest.split_at(len.min(rest.len()));
        self.rest = rest;
        self.left -= deltas;
        Some(Block {
            least: least as u64,
            least_bytes,
            deltas,
            widths,
            bits,
        })
    }
}

/// The varint `rest` begins with and its bytes; `rest` is left past it.
/// `None` for one the crate refuses: cut short, or of more than 64 bits,
/// of which the tenth byte holds the last.
fn varint<'a>(rest: &mut &'a [u8]) -> Option<(i64, &'a [u8])> {
    let end = rest.iter().take(10).position(|&byte| byte < 0x80)? + 1;
    let (bytes, after) = rest.split_at(end);
    if bytes.get(9).is_some_and(|&last| last > 1) {
        return None;
    }
    *rest = after;
    let value = bytes
        .iter()
        .rev()
        .fold(0, |value, &byte| (value << 7) + i64::from(byte & 0x7f));
    Some((value, bytes))
}

fn put_varint(out: &mut Vec<u8>, mut value: usize) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

#[cfg(test)]
pub(crate) mod tests;
