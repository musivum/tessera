# Tasks

The checks a task names:

- "Rust": `make rust-check`.
- "Suites": `make && make install && make installcheck` on PostgreSQL
  master, built with assertions and injection points; CI runs them on
  19, 18 and Greengage.
- "Specs": `.github/scripts/check-specs.sh`, judged by its exit code.
- "Entry points": `.github/scripts/check-entry-points.sh` over the
  release libraries that `make` built.

## 1. The proposal

- [x] 1.1 The proposal, the spec's change, the design and the tasks,
      reviewed by Codex and Fable and approved by the maintainer. Check:
      `openspec validate spill-decisions-c-api --strict`; "Specs"

## 2. The change

- [x] 2.1 The tests split a table and send a partition by a second
      machine, with the six calls still there; the `init` of each
      machine is given a weight below zero and one that is not finite,
      and a build an attach past its last phase; the test of a set's
      file takes `relspill`'s constant of the trailer's mark. The
      scenario "The words through C" of this change names its tests.
      Check: "Rust"; "Specs"
- [ ] 2.2 The two rules told in `tessera/spill.h`, to which the three
      structs of parameters refer, and a text of its own for
      `tess_round_step`. Check: "Suites"
- [ ] 2.3 The six calls and `TessSpillWeights` leave the headers, the
      list of operations, the layout checks, the Rust side and the tests
      that are theirs alone. The version of the table of operations
      stays 0. The lists of entry points and of the sanitizers' sites
      follow, and so does the requirement in the spec of `hash-table`,
      which names tests that go: it takes the text of this change.
      Check: "Rust"; "Suites"; "Entry points"; "Specs"
- [ ] 2.4 The documents name the machines: the design of `hash-table`,
      `docs/spill.md`, `docs/nodes.md`, the bound in
      `bounded-rust-calls`, and the roadmap's finding, which says too
      that no node calls `tess_table_spill_evictions`, and what the
      runtime requires. Check: `git grep -w` finds the six names and
      `TessSpillWeights` only in the working log `docs/plan` and in this
      change; "Specs"

## 3. The close

- [ ] 3.1 The sites that the sanitizers' runs reach, by CI's job; the
      mutants of the whole diff, as `.github/workflows/mutants.yml` runs
      them; reviews by Codex and Fable, their findings answered
- [ ] 3.2 The maintainer approves the outcome. Then `openspec archive
      spill-decisions-c-api`, what was decided goes into the design of
      `hash-table` (why no call decides beside the machines), and the
      folder of the change is deleted. Check: "Specs"
- [ ] 3.3 The pull request, with the close in it. Check: CI
