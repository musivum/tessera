## 0. How the work goes

The crate `relhash` lives in `musivum/relblocks`, so the work is in two
repositories: the hint and its choice are a pull request there, and the
benchmarks, the measurements and the documents of Tessera are pull
requests here. Every task is one commit on the branch
`relhash-prefetch-by-size` of its repository, but the opening of a pull
request, which is a step of the work. Each commit passes the checks of
its repository: here `make rust-check` and
`.github/scripts/check-specs.sh`, run with the version of OpenSpec that
`ci.yml` names; the check named in a task comes on top.

"The counters" are, as root on the Intel Mac and on the M5 Pro,
`tessera-bench --base <commit> --candidate <commit> --base-relblocks
<checkout> --candidate-relblocks <checkout> --bench <program>`, twice on
each machine: both sides are one revision of Tessera, the commit of 2.1,
and differ in the checkout of `relblocks` alone. They are judged by the
rule of the design's measurement plan; the agent asks first, the
maintainer runs and relays. The work starts when the maintainer has
decided on the narrowing of the rules that the design names.

## 1. The proposal

- [x] 1.1 Write the proposal, the design and the tasks of this change,
      with `skip_specs: true`, and its entry in the roadmap. Check:
      `openspec validate relhash-prefetch-by-size --strict`;
      `.github/scripts/check-specs.sh`

## 2. The sizes

- [ ] 2.1 `table_large` builds tables of the design's eight sizes, each
      a case of its own probed from its own ring of batches, with a
      find or insert that creates records and both gathers of records
      in no order, over a payload of one word and, where the design
      says, of several cache lines; each case's working set in the
      README entry. Check: `cargo test --locked
      -p tessera-capi --benches`; `tessera-bench --base WORKTREE
      --bench table_large`, as root and on the M5 Pro, with no FAIL and
      no UNSTABLE
- [ ] 2.2 Open Tessera's first pull request, with 2.1. Check: every item
      of its description points to a test, a command or the id of a run

## 3. The bound

- [ ] 3.1 The comparisons of the hint with its absence, on branches of
      `relblocks` never merged, the base the release Tessera names: on
      the Intel Mac a candidate with `prefetcht0` on every table; on the
      M5 Pro a candidate without a hint. The bound of each architecture
      read off those runs, as the design says, with the ids of the runs
      and the working sets, into the design. Check: in `relblocks`,
      `cargo test --locked -p relhash` on each candidate; here,
      `.github/scripts/check-specs.sh`

## 4. The choice

- [ ] 4.1 `relblocks`: the probe, the find or insert and the gathers
      choose the hint once a call by the table's size, through a
      constant parameter of their loops; `PREFETCH_MIN_BYTES` for each
      architecture beside the hint. Check: there, `cargo test --locked
      -p relhash`, `.github/scripts/check-trust.sh` and `cargo kani -p
      relhash` where it runs; the counters of `table_int32` and
      `table_large`; `tessera-bench` over the two checkouts with
      `--disasm`, over every program on both targets, and with
      `--module` on the M5 Pro
- [ ] 4.2 `relblocks`: the design of `relhash` says how the hint is
      chosen and what it gains and costs on each machine. The forecast
      of its contract names what the change touched, and its roadmap
      gets the entry for simplifying the crate's hint that its
      `CONTRIBUTING.md` asks of a change that touches parts its forecast
      did not name, with the boundary it crossed. Check: its
      `.github/scripts/check-specs.sh`
- [ ] 4.3 `relblocks`: open the pull request with 4.1 and 4.2, which
      points to the runs of Tessera's benchmarks; after its merge, a
      release of `relhash` of the third number. Check: its CI; the
      release on crates.io
- [ ] 4.4 Tessera takes the release: `cargo update -p relhash`. Check:
      `cargo metadata --locked` shows it from crates.io at that version;
      `make rust-check`; `tessera-bench --base HEAD~1 --disasm
      --same-crate relhash=relhash` shows the loops of 4.1
- [ ] 4.5 `docs/measuring.md`, beside the rule of instructions, the
      exception for a prefetch hint above its bound that the proposal
      asked for. Check: `.github/scripts/check-specs.sh`

## 5. The close

- [ ] 5.1 Close the change: delete its folder; the entry leaves the
      roadmap; the runs cited are copied to `docs/benchmarks/`; a
      finding without a decision goes to "Not placed". Check:
      `.github/scripts/check-specs.sh`; no line of the roadmap names
      `relhash-prefetch-by-size`
- [ ] 5.2 Open Tessera's second pull request, with 4.4 and what follows
      it, and with the outcome under Decision as
      `CONTRIBUTING.md`, "Closing a change", asks, and the parts it
      touched against the forecast under "Architecture". Check: every
      item of its description points to a test, a command or the id
      of a run
