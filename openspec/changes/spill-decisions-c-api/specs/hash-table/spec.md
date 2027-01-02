# Spec Delta

## MODIFIED Requirements

### Requirement: The C API over the spill of the crate
Each call of `tessera/table.h` over a build by several processes or over
the words of a spill SHALL do what the calls of the crate `relspill` do,
as the requirement of the spec of `relspill` named here says, and SHALL
return the crate's error as a status, as "The status of an error" says:

- `tess_build_counters_init`, which clears the counters before any
  participant attaches, `tess_build_take_chunk`, `tess_build_report`,
  `tess_build_add_duplicates` and `tess_build_totals`, which reads the
  duplicates only when asked for; `tess_build_stop` and
  `tess_build_stopped`: "The phases of a shared build";
- `tess_round_step`, `tess_table_spill_records`,
  `tess_table_spill_take_file` and `tess_table_spill_flags`, which
  reads whether a partition is on disk and whether one participant took
  it whole: "The rounds over a partition on disk";
- `tess_table_spill_words`, `tess_table_spill_init`, which clears the
  words and sets the budget in bytes, `tess_table_spill_partitions` and
  `tess_table_spill_add_bytes`, which adds bytes of no partition for a
  negative one: "The words of a spill";
- `tess_table_spill_evictions`, which reads how many partitions went to
  disk: "Sending partitions to disk".

These calls count and read. The machines of `tessera/spill.h` alone
SHALL decide whether a table splits, which partition goes to disk,
whether one read back splits again, and which participant takes one
whole.

Beside them the C API SHALL check what the crate leaves to its caller.
Counters, words of a spill and stop words that are null or not aligned
to 8, and words of a spill of another count than
`tess_table_spill_words` gives SHALL be refused, and a call SHALL check
every output before it writes any. The call that makes a machine of
`tessera/spill.h` SHALL refuse a weight below zero or not finite. A
participant of a round is three 4-byte words of the caller's memory,
zeroed before its first step. A step's reply SHALL be the phase the
barrier's attach gave, after an attach; 1 when the barrier elected the
participant or found it the last to leave, else 0, after a wait or a
leave. A participant that leaves a shared table or a round while it
probes SHALL first mark the word their participants share, with
`tess_shared_build_stop` or `tess_build_stop`, and the last participant
to leave SHALL read it with `tess_build_stopped` and, when it is marked,
return no record without a mark.

#### Scenario: A build alone through C
- **WHEN** one participant numbers two chunks, reports three records
  with the NULL bits 0x5, and adds two duplicates
- **THEN** the chunks are 0 and 1, and the totals are three records,
  0x5, two chunks and two duplicates
- **Verified by:** `test/tessera_table_test.c::build_alone`

#### Scenario: Wrong words and outputs
- **WHEN** a call gets counters or words of a spill that are null or
  misaligned, or null for an output it must write, a machine is made
  with a weight below zero or not finite, or a step of a round gets a
  phase or a state it does not know
- **THEN** it fails, SQLSTATE `XX000`, and no output and no word has
  changed
- **Verified by:**
  `crates/tessera-capi/tests/table.rs::the_build_counters_refuse_null_and_misaligned_words`;
  `crates/tessera-capi/tests/table.rs::outputs_are_checked_before_anything_changes`;
  `crates/tessera-capi/tests/spill.rs::the_spill_words_refuse_null_and_misaligned_words`;
  `crates/tessera-capi/tests/build.rs::the_shared_build_entry_points_refuse_what_is_no_step`;
  `crates/tessera-capi/tests/join.rs::the_join_entry_points_refuse_what_is_no_step`;
  `crates/tessera-capi/tests/group.rs::the_group_entry_points_refuse_what_is_no_step`;
  `crates/tessera-capi/tests/table.rs::a_step_refuses_a_phase_or_a_state_it_does_not_know`

#### Scenario: The words through C
- **WHEN** a machine splits a table and sends a partition to disk, and
  the entry points read the partitions, the count sent and the flags,
  take the files of a partition, and count the records of a partition
  past the split
- **THEN** they show what the machine did, give each number of a file
  once, and refuse the partition past the split
- **Verified by:**
  `crates/tessera-capi/tests/spill.rs::the_words_show_what_a_machine_decided`;
  `crates/tessera-capi/tests/build.rs::a_participant_alone_builds_a_table_that_splits_by_the_entry_points`;
  `crates/tessera-capi/tests/spill.rs::the_records_refuse_a_partition_past_the_split`

#### Scenario: A stop through C and under a node
- **WHEN** a participant of a round asks to stop before it probes, while
  it probes and after it left; and a worker under the core's `Gather`
  stops at the `LIMIT` of a RIGHT join
- **THEN** only the stop while it probes is marked, and the join returns
  no row without a pair where every inner row has one
- **Verified by:**
  `crates/tessera-capi/tests/table.rs::a_participant_marks_its_stop_only_while_it_probes`;
  `test/sql/join.sql::worker that has its share stops while it probes`

#### Scenario: A partition chosen again under a join
- **WHEN** a join, alone and with a shared table, spills with a weight
  of 10 for the partitions on disk and no limit a check
- **THEN** it frees what it holds of a partition chosen again, ends,
  and returns the core's rows
- **Verified by:**
  `test/sql/join.sql::A partition on disk chosen again`;
  `test/sql/join.sql::A shared table's partition on disk chosen again`
