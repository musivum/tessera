# A/B: f7c114885048ce4b81037e3c066561c7aa2c9c6c against 450a04dae122aaf5db217b1139351536011b8faa

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); cycles counted by pg_pmu; 6 round(s) a side, base and candidate alternating; cases ^regexp_start$; repetitions 5; workers 0; COPT -falign-functions=64; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_start | 205.865 | 206.990 | 1.009 | 1.005 | 1.002 |  |

Runs: base pg-regexp-TqIvo4, pg-regexp-uGZ4G0, pg-regexp-ipPtUq, pg-regexp-sFYCah, pg-regexp-oeyceG, pg-regexp-hGxT1i; candidate pg-regexp-YZjqDI, pg-regexp-NAH91w, pg-regexp-UlrpD3, pg-regexp-HDbEr5, pg-regexp-UiLw10, pg-regexp-dHggX5.

