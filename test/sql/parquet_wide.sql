-- Wide values of a Parquet table: a scan and ANALYZE over values that
-- together pass the size of one allocation, and the sample of wide rows.
-- No suite can make values of a gigabyte, so the limits come lowered
-- through an injection point of PostgreSQL: this suite runs only on a
-- build with injection points; on another it ends here.
\getenv libdir PG_LIBDIR
\getenv dlsuffix PG_DLSUFFIX
\set parquet_test :libdir '/tessera_parquet_test' :dlsuffix
\set parquet_module :libdir '/tessera_parquet_test'
CREATE FUNCTION parquet_test_injection() RETURNS boolean
    AS :'parquet_test', 'tessera_parquet_test_injection' LANGUAGE C STRICT;
SELECT NOT parquet_test_injection() AS skip \gset
\if :skip
DROP FUNCTION parquet_test_injection();
\quit
\endif

CREATE EXTENSION tessera;
LOAD 'tessera_nodes';
LOAD 'tessera_kernels';
CREATE EXTENSION tessera_parquet;
CREATE FUNCTION parquet_test_write(text, text) RETURNS void
    AS :'parquet_test', 'tessera_parquet_test_write' LANGUAGE C STRICT;
CREATE FUNCTION parquet_test_limits(text, bigint, bigint, bigint) RETURNS void
    AS :'parquet_test', 'tessera_parquet_test_limits' LANGUAGE C;
CREATE SERVER pq FOREIGN DATA WRAPPER tessera_parquet;

-- The limits reach each worker of a parallel plan, which says so, in the
-- wrapper's rows and in the source's batches.
\getenv abs_builddir PG_ABS_BUILDDIR
\set rows :abs_builddir '/results/parquet_files/wide_rows.parquet'
SELECT parquet_test_write(:'rows',
    '{"group_rows": 1000, "columns": [{"name": "i", "type": "int64", "range": 4000}]}');
CREATE FOREIGN TABLE t_rows (i bigint) SERVER pq OPTIONS (files :'rows');
SET max_parallel_workers_per_gather = 2;
SET min_parallel_table_scan_size = 0;
SET parallel_leader_participation = off;
SET parallel_setup_cost = 0;
SET parallel_tuple_cost = 0;
SET tessera.scan_parallel_setup_cost = 0;
SELECT parquet_test_limits(:'parquet_module', 1000, NULL, NULL);
SET tessera.enable = off;
EXPLAIN (COSTS OFF) SELECT count(i) FROM t_rows;
SELECT count(i) FROM t_rows;
RESET tessera.enable;
EXPLAIN (COSTS OFF) SELECT count(i) FROM t_rows;
SELECT count(i) FROM t_rows;
SELECT parquet_test_limits(:'parquet_module', NULL, NULL, NULL);
RESET tessera.scan_parallel_setup_cost;
RESET parallel_tuple_cost;
RESET parallel_setup_cost;
RESET parallel_leader_participation;
RESET min_parallel_table_scan_size;
RESET max_parallel_workers_per_gather;

DROP FOREIGN TABLE t_rows;
DROP SERVER pq;
DROP FUNCTION parquet_test_injection(), parquet_test_write(text, text),
    parquet_test_limits(text, bigint, bigint, bigint);
DROP EXTENSION tessera_parquet;
DROP EXTENSION tessera;
