# A/B: ba60774dc0d6c470a4f20d137dd8959f73ac263d against 62cf88c3865f54b7e5874f5cc852d9d58922af19

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); cycles counted by pg_pmu; 2 round(s) a side, base and candidate alternating; cases ^regexp_(q29|word|word_absent|host|g_digits|g_path|start|nth)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_g_digits | 347.465 | 345.775 | 0.991 | 0.995 | 1.005 |  |
| regexp_g_path | 1222.150 | 1210.344 | 0.993 | 0.990 | 1.005 |  |
| regexp_host | 94.088 | 98.716 | 1.044 | 1.049 | 1.000 | **slower** |
| regexp_nth | 270.367 | 276.107 | 1.018 | 1.021 | 0.999 | **slower** |
| regexp_q29 | 78.020 | 79.271 | 1.023 | 1.016 | 1.007 |  |
| regexp_start | 206.017 | 208.383 | 1.011 | 1.011 | 1.016 |  |
| regexp_word | 21.407 | 21.561 | 1.010 | 1.007 | 1.007 |  |
| regexp_word_absent | 20.939 | 21.181 | 1.000 | 1.012 | 0.984 |  |

Runs: base pg-regexp-r595yp, pg-regexp-wIS7et; candidate pg-regexp-x1Ki1q, pg-regexp-EUynBQ.

Cycles move with memory, the processor's state and the code's place, as a time does: count the instructions of the case too (--counters without --cycles), and where they did not move, compare the machine code's places (tessera-bench --disasm --module nodes --function NAME).

