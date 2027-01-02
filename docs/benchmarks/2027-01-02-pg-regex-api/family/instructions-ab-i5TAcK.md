# A/B: ba60774dc0d6c470a4f20d137dd8959f73ac263d against 62cf88c3865f54b7e5874f5cc852d9d58922af19

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); instructions counted by pg_pmu; 1 round(s) a side, base and candidate alternating; cases ^regexp_(q29|word|word_absent|host|g_digits|g_path|start|nth)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of instructions over the base's; below 1 is less. `min` compares the least count of instructions of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M instructions | candidate, M instructions | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_g_digits | 1499.300 | 1493.948 | 0.996 | 0.996 | 1.000 |  |
| regexp_g_path | 5183.157 | 5152.674 | 0.994 | 0.994 | 1.000 |  |
| regexp_host | 535.182 | 535.802 | 1.001 | 1.001 | 1.000 |  |
| regexp_nth | 854.114 | 864.190 | 1.012 | 1.012 | 1.000 | **slower** |
| regexp_q29 | 469.134 | 470.025 | 1.002 | 1.002 | 1.000 |  |
| regexp_start | 536.988 | 537.801 | 1.001 | 1.002 | 1.000 |  |
| regexp_word | 131.549 | 131.578 | 1.000 | 1.000 | 1.000 |  |
| regexp_word_absent | 122.879 | 122.901 | 1.000 | 1.000 | 1.000 |  |

Runs: base pg-regexp-xt5T3Y; candidate pg-regexp-7IIFEC.

A count does not move with the code's place: a flagged case runs more instructions. Compare the machine code of the functions it runs (tessera-bench --disasm --module nodes --function NAME); a change that trades instructions for memory is judged by time.

