//! The entry points of a table that spills, declared in
//! `include/tessera/table.h`: the state of its partitions
//! (`tessera_kernels::shared_spill`), a process's own or the one a shared
//! table's participants share, which the machines of a spill decide on;
//! the steps of a round over a partition; and the filling of a shared
//! Bloom filter.

use std::cell::Cell;
use std::ffi::c_int;
use std::sync::atomic::AtomicU64;

use anyhow::Context;
use tessera_core::RowMaskView;
use tessera_kernels::phases::Participant;
use tessera_kernels::shared_spill::{LocalSpill, SharedSpill, check_words, words_for};
use tessera_kernels::table::bloom;

use super::mask::Mask;
use super::status::{Code, Status, guard};
use super::table::{output, values};

/// Refuse words in shared memory, named `what`, that are null or not
/// aligned to 8, before a slice or a reference is made of them.
pub(super) fn check_aligned(words: *mut u64, what: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !words.is_null() && words.addr().is_multiple_of(8),
        "{what} must be aligned to 8 bytes"
    );
    Ok(())
}

/// Refuse spill words that are null, misaligned, or of a count that is
/// no spill's, before a slice is made of them.
pub(super) fn check_spill_words(words: *mut u64, nwords: usize) -> anyhow::Result<()> {
    check_aligned(words, "a spill's words")?;
    Ok(check_words(nwords)?)
}

/// The shared state at `words`, of `nwords` words; null or misaligned
/// words, and a count of words that is no spill's, are refused.
///
/// # Safety
///
/// `words` is refused as above, or aligned to 8 and valid for reads and
/// writes of `nwords` words, reached only through shared spills, for
/// `'a`.
unsafe fn spill<'a>(words: *mut u64, nwords: usize) -> anyhow::Result<SharedSpill<'a>> {
    check_spill_words(words, nwords)?;
    // SAFETY: the caller's contract; an `AtomicU64` has the size and
    // alignment of a `u64`.
    let words = unsafe { std::slice::from_raw_parts(words.cast::<AtomicU64>(), nwords) };
    Ok(SharedSpill::new(words)?)
}

/// A process's own state at `words`, of `nwords` words; null or
/// misaligned words, and a count of words that is no spill's, are
/// refused.
///
/// # Safety
///
/// `words` is refused as above, or aligned to 8 and valid for reads and
/// writes of `nwords` words, which this thread alone reaches, only
/// through local spills, for `'a`.
unsafe fn local<'a>(words: *mut u64, nwords: usize) -> anyhow::Result<LocalSpill<'a>> {
    check_spill_words(words, nwords)?;
    // SAFETY: the caller's contract; a `Cell<u64>` has the size and
    // alignment of a `u64`.
    let words = unsafe { std::slice::from_raw_parts(words.cast::<Cell<u64>>(), nwords) };
    Ok(LocalSpill::new(words)?)
}

/// A partition number from C, where -1 stands for none.
fn partition_of(partition: i32) -> Option<u32> {
    u32::try_from(partition).ok()
}

/// `tess_table_spill_words`: the words of the shared state for up to
/// `capacity` partitions.
///
/// # Safety
///
/// `nwords` must be writable; `status` as for every entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_words(
    capacity: c_int,
    nwords: *mut usize,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let capacity = usize::try_from(capacity).context("a negative capacity")?;
            let nwords = output(nwords, "word count")?;
            nwords.write(words_for(capacity)?);
            Ok(())
        })
    }
}

/// `tess_table_spill_init`: clear the state, shared or a process's own,
/// for a budget, before any participant uses it.
///
/// # Safety
///
/// As for [`spill`] when `shared`, with no participant using it, and for
/// [`local`] otherwise; `status` as for every entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_init(
    words: *mut u64,
    nwords: usize,
    shared: bool,
    budget: u64,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            if shared {
                spill(words, nwords)?.init(budget);
            } else {
                local(words, nwords)?.init(budget);
            }
            Ok(())
        })
    }
}

/// `tess_table_spill_partitions`: the partitions, 0 while whole.
///
/// # Safety
///
/// As for [`spill`]; `partitions` must be writable; `status` as for
/// every entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_partitions(
    words: *mut u64,
    nwords: usize,
    partitions: *mut u32,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let partitions = output(partitions, "partition count")?;
            partitions.write(spill(words, nwords)?.partitions());
            Ok(())
        })
    }
}

/// `tess_table_spill_add_bytes`: add bytes of chunks in memory, of a
/// partition or of none (-1); whether they pass the budget into `over`.
///
/// # Safety
///
/// As for [`tess_table_spill_init`]; `over` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_add_bytes(
    words: *mut u64,
    nwords: usize,
    shared: bool,
    delta: i64,
    partition: i32,
    over: *mut bool,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let partition = partition_of(partition);
            let over = output(over, "flag")?;
            over.write(if shared {
                spill(words, nwords)?.add_bytes(delta, partition)?
            } else {
                local(words, nwords)?.add_bytes(delta, partition)?
            });
            Ok(())
        })
    }
}

/// `tess_table_spill_evictions`: the partitions sent to disk so far.
///
/// # Safety
///
/// As for [`spill`]; `evictions` must be writable; `status` as for every
/// entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_evictions(
    words: *mut u64,
    nwords: usize,
    evictions: *mut u64,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let evictions = output(evictions, "count")?;
            evictions.write(spill(words, nwords)?.evictions());
            Ok(())
        })
    }
}

/// `tess_table_spill_flags`: whether a partition went to disk, and
/// whether one participant took it whole.
///
/// # Safety
///
/// As for [`spill`]; `on_disk` and `alone` must be writable; `status` as
/// for every entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_flags(
    words: *mut u64,
    nwords: usize,
    partition: u32,
    on_disk: *mut bool,
    alone: *mut bool,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let spill = spill(words, nwords)?;
            let on_disk = output(on_disk, "flag")?;
            let alone = output(alone, "flag")?;
            on_disk.write(spill.on_disk(partition)?);
            alone.write(spill.alone(partition)?);
            Ok(())
        })
    }
}

/// `tess_table_spill_records`: add records to a partition, then its
/// records into `records` unless null; a partition past the partitions in
/// force is refused, whatever it adds or asks.
///
/// # Safety
///
/// As for [`spill`]; `records` null or writable; `status` as for every
/// entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_records(
    words: *mut u64,
    nwords: usize,
    partition: u32,
    added: u64,
    records: *mut u64,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let spill = spill(words, nwords)?;
            // Checked before the records are added, so that a refused
            // place adds none.
            let out = if records.is_null() {
                None
            } else {
                Some(output(records, "count of records")?)
            };
            if added > 0 {
                spill.add_records(partition, added)?;
            }
            let held = spill.records(partition)?;
            if let Some(out) = out {
                out.write(held);
            }
            Ok(())
        })
    }
}

/// `tess_table_spill_take_file`: the next file of a partition's inner or
/// outer rows to read, the partitions' count standing for the resident
/// ones' outer rows.
///
/// # Safety
///
/// As for [`spill`]; `file` must be writable; `status` as for every entry
/// point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_table_spill_take_file(
    words: *mut u64,
    nwords: usize,
    partition: u32,
    outer: bool,
    file: *mut u32,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let file = output(file, "file")?;
            file.write(spill(words, nwords)?.take_file(partition, outer)?);
            Ok(())
        })
    }
}

/// `tess_round_step`: a round participant's next action, given what its
/// barrier operation returned.
///
/// # Safety
///
/// `participant` must point to a participant this process alone uses,
/// zeroed before its first step; `action` must be writable; `status` as
/// for every entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_round_step(
    participant: *mut Participant,
    reply: u32,
    action: *mut u32,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let participant = participant.as_mut().context("a null participant")?;
            let action = output(action, "action")?;
            action.write(participant.round_step(reply)? as u32);
            Ok(())
        })
    }
}

/// `tess_bloom_add_atomic`: set the bits of a batch's hashes in a filter
/// several participants fill at once.
///
/// # Safety
///
/// `words` as for [`bloom::add_atomic`]; `rows` a valid mask; `hashes` a
/// hash per row; `status` as for every entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tess_bloom_add_atomic(
    words: *mut u64,
    nwords: usize,
    hashes: *const u32,
    rows: *const Mask,
    status: *mut Status,
) -> Code {
    // SAFETY: the caller's contract.
    unsafe {
        guard(status, || {
            let rows: RowMaskView<'_> = rows.as_ref().context("a null row mask")?.view()?;
            let hashes = values(hashes, rows.nrows(), "hashes")?;
            Ok(bloom::add_atomic(words, nwords, hashes, &rows)?)
        })
    }
}
