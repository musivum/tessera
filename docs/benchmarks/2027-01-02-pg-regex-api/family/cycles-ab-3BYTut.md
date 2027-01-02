# A/B: f7c114885048ce4b81037e3c066561c7aa2c9c6c against 450a04dae122aaf5db217b1139351536011b8faa

PostgreSQL 19 (/Users/darthunix/git/tessera-pg-regex-api/target/pg19/bin/pg_config); cycles counted by pg_pmu; 3 round(s) a side, base and candidate alternating; cases ^regexp_(word|word_absent|g_path|filter_path|filter_host|ci_filter_path|match_host|match_piece|turns|class_digits|word_bound_scripts)$; repetitions 3; workers 0; COPT none; Now drawing from 'AC Power'.

Each ratio is the candidate's count of cycles over the base's; below 1 is less. `min` compares the least count of cycles of any run, `median` the mean of the runs' medians, `control` the medians of mode off, without Tessera, which move with the machine, not with the change. A case is flagged when it moves past 1% by its minimum and by its median beyond the control.

`disk` compares the kB the plan's nodes report written to disk (Disk Usage, which the core's sort and hash join do not print), where either side wrote any, and is flagged past the same threshold where every count of a side wrote the same; with parallel workers it varies and is not judged. A case is counted fairly only where all its counts on both sides ran one plan shape: EXPLAIN ANALYZE counts the rows of a row-wise node one by one and of a batch node batch by batch. A case whose plans differ has no ratio and is marked `plan differs`, and one whose control's plans differ has no control.

## regexp

| case | base, M cycles | candidate, M cycles | min | median | control | |
|---|---:|---:|---:|---:|---:|---|
| regexp_ci_filter_path | 32.755 | 33.246 | 1.007 | 1.015 | 0.992 |  |
| regexp_class_digits | 91.665 | 91.294 | 0.997 | 0.996 | 0.994 |  |
| regexp_filter_host | 21.123 | 21.293 | 0.992 | 1.008 | 1.003 |  |
| regexp_filter_path | 24.754 | 24.985 | 1.003 | 1.009 | 1.006 |  |
| regexp_g_path | 1223.648 | 1217.352 | 0.993 | 0.995 | 1.002 |  |
| regexp_match_host | 185.380 | 185.040 | 0.996 | 0.998 | 0.999 |  |
| regexp_match_piece | 123.157 | 120.450 | 0.996 | 0.978 | 1.004 |  |
| regexp_turns | 19.314 | 19.415 | 1.011 | 1.005 | 0.999 |  |
| regexp_word | 21.784 | 21.580 | 0.998 | 0.991 | 0.998 |  |
| regexp_word_absent | 21.105 | 20.944 | 0.997 | 0.992 | 0.992 |  |
| regexp_word_bound_scripts | 298.072 | 299.156 | 1.004 | 1.004 | 1.006 |  |

Runs: base pg-regexp-r28Ul5, pg-regexp-ThptmO, pg-regexp-OTIYuF; candidate pg-regexp-f2xhgV, pg-regexp-yLSxRJ, pg-regexp-e1ckFq.

