# A/B: f7c114885048ce4b81037e3c066561c7aa2c9c6c against 450a04dae122aaf5db217b1139351536011b8faa

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); cycles counted by pg_pmu; 3 round(s) a side, base and candidate alternating; cases ^regexp_(start|nth|host|q29|g_digits)$; repetitions 3; workers 0; COPT -falign-functions=64; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_g_digits | 368.492 | 347.251 | 0.998 | 0.942 | 0.981 |  |
| regexp_host | 99.746 | 95.820 | 0.978 | 0.961 | 0.984 | faster |
| regexp_nth | 272.917 | 272.697 | 1.018 | 0.999 | 0.976 | **slower** |
| regexp_q29 | 79.897 | 79.053 | 1.000 | 0.989 | 0.991 |  |
| regexp_start | 208.263 | 207.498 | 1.008 | 0.996 | 0.981 |  |

Runs: base pg-regexp-z8mRUv, pg-regexp-kKrNDy, pg-regexp-VPEr2G; candidate pg-regexp-CuyEvi, pg-regexp-gzFH4Z, pg-regexp-oAT8mF.

Cycles move with memory, the processor's state and the code's place, as a time does: count the instructions of the case too (--counters without --cycles), and where they did not move, compare the machine code's places (tessera-bench --disasm --module nodes --function NAME).

