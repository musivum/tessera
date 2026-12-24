//! What the layout probes give the C side, which compares it with its
//! headers when a module loads (`include/tessera/kernels_layout.h`).

/// The layout of a type as a run of values: its size, its alignment and
/// the offset of each field, in the fields' order. Every field must be
/// named, or it does not compile. A type named without its fields is one
/// that C keeps opaque: its size and alignment alone.
macro_rules! layout_of {
    ($type:ident) => {
        &[size_of::<$type>(), align_of::<$type>()]
    };
    ($type:ident: $($field:ident),+) => {
        const {
            let _: fn($type) = |$type { $($field: _),+ }| ();
            &[size_of::<$type>(), align_of::<$type>(), $(offset_of!($type, $field)),+]
        }
    };
}
pub(super) use layout_of;

/// The value of `kind` among `runs`, which follow one another from the
/// kind `first` on; 0 for a kind outside them.
pub(super) fn value_of(kind: impl Into<i64>, first: impl Into<i64>, runs: &[&[usize]]) -> usize {
    usize::try_from(kind.into() - first.into())
        .ok()
        .and_then(|at| runs.iter().copied().flatten().nth(at))
        .copied()
        .unwrap_or(0)
}
