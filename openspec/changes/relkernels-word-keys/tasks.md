Every task is one commit on the branch `relkernels-word-keys`. Each
commit passes `make rust-check` and `.github/scripts/check-specs.sh`;
the check named in a task comes on top.

## 1. The proposal

- [x] 1.1 The proposal, the design and the tasks, with `skip_specs:
      true`. Check: `openspec validate relkernels-word-keys --strict`

## 2. The constant

- [ ] 2.1 `#[doc(hidden)]` on `SetValue::WORD_KEYS`, with the reason
      in its documentation; the module `set` describes the bound
      without a link to it, and when a word is compared whole, in its
      documentation and in that of `in_set`; the listing of the public
      API. Check: `cargo test --locked -p relkernels`;
      `RUSTDOCFLAGS=-Dwarnings cargo doc --locked -p relkernels
      --no-deps`; `cargo +nightly-2026-09-11 public-api -p relkernels
      -sss` against `openspec/specs/relkernels/public-api.txt`, as CI
      runs it

## 3. The close

- [ ] 3.1 Close the change: the design of `relkernels` says why
      measured bounds stay out of the public API; delete the change's
      folder. Check: `.github/scripts/check-specs.sh`; no folder of the
      change left
