# A/B: e06c8f9bee98d209f9cc17cdfd67b50ebc0ebeac against 27e7e153b4149ce6682b0feadd23bede17a40206

PostgreSQL 19 (/Users/darthunix/git/tessera-regexp-brackets/target/pg19/bin/pg_config); cycles counted by pg_pmu; 2 round(s) a side, base and candidate alternating; cases ^regexp_(ascii_g|ascii_named_g|range|range_spelled|ci_range|ci_range_spelled)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_ascii_g | 4129.395 | 1703.671 | 0.413 | 0.413 | 1.012 | faster |
| regexp_ascii_named_g | 1722.317 | 1711.152 | 0.996 | 0.994 | 1.010 |  |
| regexp_ci_range | 257.521 | 92.112 | 0.355 | 0.358 | 1.016 | faster |
| regexp_ci_range_spelled | 94.655 | 91.474 | 1.001 | 0.966 | 1.011 |  |
| regexp_range | 257.723 | 92.852 | 0.358 | 0.360 | 1.009 | faster |
| regexp_range_spelled | 92.040 | 91.749 | 1.002 | 0.997 | 1.006 |  |

Runs: base pg-regexp-X9cY0V, pg-regexp-d8c7Jp; candidate pg-regexp-cCjQjp, pg-regexp-sfQNJg.

