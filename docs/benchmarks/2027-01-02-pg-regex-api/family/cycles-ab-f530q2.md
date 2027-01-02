# A/B: ba60774dc0d6c470a4f20d137dd8959f73ac263d against 62cf88c3865f54b7e5874f5cc852d9d58922af19

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); cycles counted by pg_pmu; 2 round(s) a side, base and candidate alternating; cases ^regexp_(filter_path|filter_host|match_host|match_piece|turns|word_bound_scripts|ci_filter_path|class_digits)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_ci_filter_path | 32.813 | 33.402 | 1.006 | 1.018 | 1.003 |  |
| regexp_class_digits | 93.341 | 91.641 | 0.992 | 0.982 | 0.957 |  |
| regexp_filter_host | 21.134 | 21.532 | 0.997 | 1.019 | 1.001 |  |
| regexp_filter_path | 25.177 | 25.423 | 1.019 | 1.010 | 0.999 | **slower** |
| regexp_match_host | 185.530 | 184.192 | 0.997 | 0.993 | 1.003 |  |
| regexp_match_piece | 121.198 | 120.660 | 0.996 | 0.996 | 1.002 |  |
| regexp_turns | 19.343 | 19.500 | 0.996 | 1.008 | 1.008 |  |
| regexp_word_bound_scripts | 298.714 | 299.579 | 1.001 | 1.003 | 0.999 |  |

Runs: base pg-regexp-QzzJrb, pg-regexp-IsSHt9; candidate pg-regexp-2mzRYW, pg-regexp-OagjLe.

Cycles move with memory, the processor's state and the code's place, as a time does: count the instructions of the case too (--counters without --cycles), and where they did not move, compare the machine code's places (tessera-bench --disasm --module nodes --function NAME).

