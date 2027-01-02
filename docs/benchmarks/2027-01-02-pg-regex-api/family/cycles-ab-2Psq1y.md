# A/B: 3c8381f7b9b27fc79d67bebf0a2829c65536cc0d against 450a04dae122aaf5db217b1139351536011b8faa

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); cycles counted by pg_pmu; 3 round(s) a side, base and candidate alternating; cases ^regexp_(host|nth|q29|start|filter_path|word)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_filter_path | 24.957 | 24.965 | 1.001 | 1.000 | 0.999 |  |
| regexp_host | 94.923 | 94.932 | 1.008 | 1.000 | 0.994 |  |
| regexp_nth | 273.508 | 272.166 | 1.001 | 0.995 | 0.985 |  |
| regexp_q29 | 78.689 | 78.690 | 0.991 | 1.000 | 0.994 |  |
| regexp_start | 206.956 | 209.114 | 1.010 | 1.010 | 0.986 | **slower** |
| regexp_word | 21.785 | 21.588 | 0.980 | 0.991 | 0.998 |  |

Runs: base pg-regexp-PqRCWu, pg-regexp-y8rzAv, pg-regexp-KtsL0n; candidate pg-regexp-cjh2kR, pg-regexp-yCYOTd, pg-regexp-2hK58S.

Cycles move with memory, the processor's state and the code's place, as a time does: count the instructions of the case too (--counters without --cycles), and where they did not move, compare the machine code's places (tessera-bench --disasm --module nodes --function NAME).

