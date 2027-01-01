# A/B: e06c8f9bee98d209f9cc17cdfd67b50ebc0ebeac against 27e7e153b4149ce6682b0feadd23bede17a40206

PostgreSQL 19 (/Users/darthunix/git/tessera-regexp-brackets/target/pg19/bin/pg_config); instructions counted by pg_pmu; 1 round(s) a side, base and candidate alternating; cases ^regexp_(ascii_g|ascii_named_g|range|range_spelled|ci_range|ci_range_spelled)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of instructions over the base's; below 1 is less. `min` compares the least count of instructions of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M instructions | candidate, M instructions | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_ascii_g | 21969.026 | 8506.608 | 0.387 | 0.387 | 1.000 | faster |
| regexp_ascii_named_g | 8506.593 | 8506.628 | 1.000 | 1.000 | 1.000 |  |
| regexp_ci_range | 1100.148 | 310.358 | 0.282 | 0.282 | 1.000 | faster |
| regexp_ci_range_spelled | 311.189 | 311.189 | 1.000 | 1.000 | 1.000 |  |
| regexp_range | 1089.104 | 310.118 | 0.285 | 0.285 | 1.000 | faster |
| regexp_range_spelled | 310.976 | 310.980 | 1.000 | 1.000 | 1.000 |  |

Runs: base pg-regexp-RcQUX9; candidate pg-regexp-JopMyb.

