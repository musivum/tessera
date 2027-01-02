# A/B: f7c114885048ce4b81037e3c066561c7aa2c9c6c against 450a04dae122aaf5db217b1139351536011b8faa

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); instructions counted by pg_pmu; 1 round(s) a side, base and candidate alternating; cases ^regexp_(filter_path|filter_host|match_host|match_piece|turns|word_bound_scripts|ci_filter_path|class_digits)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of instructions over the base's; below 1 is less. `min` compares the least count of instructions of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M instructions | candidate, M instructions | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_ci_filter_path | 202.233 | 202.181 | 1.000 | 1.000 | 1.000 |  |
| regexp_class_digits | 295.069 | 295.822 | 1.002 | 1.003 | 1.000 |  |
| regexp_filter_host | 133.591 | 133.609 | 1.000 | 1.000 | 1.000 |  |
| regexp_filter_path | 148.688 | 148.724 | 1.000 | 1.000 | 0.999 |  |
| regexp_match_host | 969.952 | 970.023 | 1.000 | 1.000 | 1.000 |  |
| regexp_match_piece | 583.649 | 583.703 | 1.000 | 1.000 | 0.999 |  |
| regexp_turns | 115.893 | 115.992 | 1.001 | 1.001 | 1.000 |  |
| regexp_word_bound_scripts | 1282.095 | 1282.177 | 1.000 | 1.000 | 1.000 |  |

Runs: base pg-regexp-pgKNlm; candidate pg-regexp-4SnJnS.

