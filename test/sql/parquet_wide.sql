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

-- The limits reach each worker of a parallel plan, which says so at the
-- level log, in the wrapper's rows and in the source's batches.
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
SET client_min_messages = log;
SET tessera.enable = off;
EXPLAIN (COSTS OFF) SELECT count(i) FROM t_rows;
SELECT count(i) FROM t_rows;
RESET tessera.enable;
EXPLAIN (COSTS OFF) SELECT count(i) FROM t_rows;
SELECT count(i) FROM t_rows;
RESET client_min_messages;
SELECT parquet_test_limits(:'parquet_module', NULL, NULL, NULL);
RESET tessera.scan_parallel_setup_cost;
RESET parallel_tuple_cost;
RESET parallel_setup_cost;
RESET parallel_leader_participation;
RESET min_parallel_table_scan_size;
RESET max_parallel_workers_per_gather;

-- spec: parquet-fdw/Values that pass one allocation together
-- Strings read as text and as bytea under arenas of 1000 bytes: the
-- wrapper's rows make those of a window of a group at once, the source
-- those of a batch, ANALYZE those of the rows it samples of a window. In
-- groups of eight rows: strings that fill one arena exactly, and one byte
-- more; NULLs and strings of 126 and 127 bytes, with headers of one byte
-- and of four, beside one that fills an arena with its header; that one
-- alone; and one alone of a byte more, which still gets an arena. Then a
-- group of 300 rows, cut past the words of a mask. A notice tells each
-- cut of a column's strings.
CREATE FUNCTION parquet_test_point(text, text, bool) RETURNS void
    AS :'parquet_test', 'tessera_parquet_test_point' LANGUAGE C STRICT;
CREATE FUNCTION parquet_test_asks(text, int, int) RETURNS TABLE (col text, n int, ask text, value text)
    AS :'parquet_test', 'tessera_parquet_test_asks' LANGUAGE C STRICT;
CREATE FUNCTION parquet_test_holds() RETURNS bigint
    AS :'parquet_test', 'tessera_parquet_test_holds' LANGUAGE C STRICT;
-- The rows two queries differ by, counted both ways.
CREATE FUNCTION differ(a text, b text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE n bigint;
BEGIN
    EXECUTE format('SELECT count(*) FROM ((%1$s EXCEPT ALL %2$s) UNION ALL (%2$s EXCEPT ALL %1$s)) d',
                   '(' || a || ')', '(' || b || ')') INTO n;
    RETURN n;
END $$;
CREATE TABLE h_eights AS
SELECT i::int, repeat(chr(97 + i::int % 26), len) AS s, convert_to(repeat(chr(97 + i::int % 26), len), 'UTF8') AS b
FROM unnest(ARRAY[126, 126, 126, 126, 126, 126, 126, 110,
                  126, 126, 126, 126, 126, 126, 126, 111,
                  126, 127, NULL, 126, 127, 0, NULL, 996,
                  NULL, NULL, NULL, 996, NULL, NULL, NULL, NULL,
                  NULL, NULL, 997, NULL, NULL, NULL, NULL, NULL]) WITH ORDINALITY l(len, i);
CREATE TABLE h_long AS
SELECT i, repeat(chr(97 + i % 26), len) AS s, convert_to(repeat(chr(97 + i % 26), len), 'UTF8') AS b
FROM (SELECT i, CASE WHEN i % 11 <> 0 THEN i * 37 % 251 END AS len FROM generate_series(1, 300) i) l;
\set eights :abs_builddir '/results/parquet_files/wide_eights.parquet'
\set long :abs_builddir '/results/parquet_files/wide_long.parquet'
SELECT parquet_test_write(:'eights', json_build_object('group_rows', 8, 'columns', json_build_array(
    json_build_object('name', 'i', 'type', 'int32', 'values', (SELECT json_agg(i ORDER BY i) FROM h_eights)),
    json_build_object('name', 's', 'type', 'bytes', 'values', (SELECT json_agg(s ORDER BY i) FROM h_eights))))::text);
SELECT parquet_test_write(:'long', json_build_object('group_rows', 300, 'columns', json_build_array(
    json_build_object('name', 'i', 'type', 'int32', 'values', (SELECT json_agg(i ORDER BY i) FROM h_long)),
    json_build_object('name', 's', 'type', 'bytes', 'values', (SELECT json_agg(s ORDER BY i) FROM h_long))))::text);
CREATE FOREIGN TABLE t_eights (i int, s text, b bytea OPTIONS (column 's')) SERVER pq OPTIONS (files :'eights');
CREATE FOREIGN TABLE t_long (i int, s text, b bytea OPTIONS (column 's')) SERVER pq OPTIONS (files :'long');
SELECT parquet_test_limits(:'parquet_module', 1000, NULL, NULL);
SELECT parquet_test_point(:'parquet_module', 'tessera-parquet-strings-cut', true);
-- The wrapper's rows.
SET tessera.enable = off;
CREATE TEMP TABLE r_eights AS SELECT * FROM t_eights;
CREATE TEMP TABLE r_long AS SELECT * FROM t_long;
SELECT differ('TABLE r_eights', 'TABLE h_eights') AS eights, differ('TABLE r_long', 'TABLE h_long') AS long;
DROP TABLE r_eights, r_long;
RESET tessera.enable;
-- The source's batches, whole, and the rows a filter leaves of them.
EXPLAIN (COSTS OFF) SELECT * FROM t_long;
CREATE TEMP TABLE r_eights AS SELECT * FROM t_eights;
CREATE TEMP TABLE r_long AS SELECT * FROM t_long;
SELECT differ('TABLE r_eights', 'TABLE h_eights') AS eights, differ('TABLE r_long', 'TABLE h_long') AS long;
DROP TABLE r_eights, r_long;
CREATE TEMP TABLE r_long AS SELECT s, b FROM t_long WHERE i > 20 AND i % 3 = 0;
SELECT differ('TABLE r_long', 'SELECT s, b FROM h_long WHERE i > 20 AND i % 3 = 0') AS filtered;
DROP TABLE r_long;
-- In a worker of a parallel plan, which reads the one group while the
-- leader reads none: the wrapper's rows, then the source's batches. The
-- context of a notice tells that a worker made the cut.
\set SHOW_CONTEXT always
BEGIN;
SET LOCAL max_parallel_workers_per_gather = 2;
SET LOCAL min_parallel_table_scan_size = 0;
SET LOCAL parallel_leader_participation = off;
SET LOCAL parallel_setup_cost = 0;
SET LOCAL parallel_tuple_cost = 0;
SET LOCAL tessera.scan_parallel_setup_cost = 0;
SET LOCAL tessera.enable = off;
EXPLAIN (COSTS OFF) SELECT * FROM t_long;
CREATE TEMP TABLE r_rows AS SELECT * FROM t_long;
SET LOCAL tessera.enable = on;
EXPLAIN (COSTS OFF) SELECT * FROM t_long;
CREATE TEMP TABLE r_batches AS SELECT * FROM t_long;
COMMIT;
\set SHOW_CONTEXT errors
SELECT differ('TABLE r_rows', 'TABLE h_long') AS rows, differ('TABLE r_batches', 'TABLE h_long') AS batches;
DROP TABLE r_rows, r_batches;
-- A batch asked for its last row, then for the others, which are cut: the
-- first ask's strings are where they were.
CREATE TEMP TABLE r_asks AS SELECT * FROM parquet_test_asks('SELECT i, s, b FROM t_long', 64, 0);
SELECT ask, count(*), count(value) FROM r_asks GROUP BY ask ORDER BY ask;
SELECT differ('TABLE r_asks',
    $$SELECT c, i - 1, a, CASE c WHEN 'i' THEN i::text WHEN 's' THEN s ELSE b::text END
      FROM h_long, unnest(ARRAY['i', 's', 'b']) c, unnest(ARRAY['first', 'second', 'kept', 'again']) a
      WHERE i <= 64 AND (a = 'second') = (i < 64)$$) AS asks_differ;
DROP TABLE r_asks;
-- ANALYZE: every row sampled, so the statistics are those of the heap.
ANALYZE t_eights;
ANALYZE t_long;
ANALYZE h_eights, h_long;
SELECT count(*) AS columns,
       count(*) FILTER (WHERE (t.null_frac, t.n_distinct, t.most_common_vals::text, t.histogram_bounds::text)
                              IS DISTINCT FROM
                              (h.null_frac, h.n_distinct, h.most_common_vals::text, h.histogram_bounds::text)) AS differ
FROM pg_stats t JOIN pg_stats h ON h.tablename = replace(t.tablename, 't_', 'h_') AND h.attname = t.attname
WHERE t.tablename IN ('t_eights', 't_long');
SELECT parquet_test_point(:'parquet_module', 'tessera-parquet-strings-cut', false);
-- A cancel between two arenas of a cut.
\set loop_module :libdir '/tessera_interrupt_test'
\set interrupt_test :loop_module :dlsuffix
\getenv abs_srcdir PG_ABS_SRCDIR
\set loop_watch :abs_srcdir '/sql/include/loop_watch.sql'
\set ECHO none
\i :loop_watch
\set ECHO all
SELECT loop_cancelled(:'loop_module', 'string runs', 'SELECT * FROM t_long');
-- The cut let go of the window's array it took the rows' bytes from.
SELECT parquet_test_holds() AS left_after_the_cancel;
SELECT parquet_test_limits(:'parquet_module', NULL, NULL, NULL);
DROP FUNCTION workers_launched(text), loop_cancelled_everywhere(text, text, text),
    loop_flagged(text, text, text), loop_cancelled(text, text, text, integer, boolean),
    loop_turns(text, text, text);
DROP FUNCTION interrupt_loop(text, text, integer, boolean, boolean), interrupt_turns();

-- spec: parquet-fdw/A sample of wide rows
-- 200 rows of 5000 bytes beside an integer of one value and their number:
-- by the footer a row's values are about 5012 bytes, and 5064 with its
-- tuple's headers, so a sample of 105 500 bytes holds 20, where it would
-- hold 21 by the values alone. ANALYZE VERBOSE tells the rows sampled, in a
-- second session, whose other lines the suite leaves out. The rows are
-- drawn from all the groups: the first 20 alone would be drawn once in some
-- 10^27 times.
\set wide :abs_builddir '/results/parquet_files/wide_sample.parquet'
SELECT parquet_test_write(:'wide', json_build_object('group_rows', 50, 'columns', json_build_array(
    json_build_object('name', 'i', 'type', 'int32', 'values', (SELECT json_agg(7) FROM generate_series(1, 200))),
    json_build_object('name', 'n', 'type', 'int32', 'values', (SELECT json_agg(n ORDER BY n) FROM generate_series(1, 200) n)),
    json_build_object('name', 's', 'type', 'bytes', 'values',
        (SELECT json_agg(repeat(chr(97 + n % 26), 5000) ORDER BY n) FROM generate_series(1, 200) n))))::text);
CREATE FOREIGN TABLE t_wide (i int, n int, s bytea) SERVER pq OPTIONS (files :'wide');
SELECT setting AS bindir FROM pg_config WHERE name = 'BINDIR' \gset
\setenv WIDE_PSQL :bindir/psql
\setenv WIDE_DB :DBNAME
SELECT parquet_test_limits(:'parquet_module', NULL, NULL, 105500);
\! "$WIDE_PSQL" -X -q -d "$WIDE_DB" -c "ANALYZE VERBOSE t_wide" 2>&1 | grep -E 'ERROR|rows sampled'
SELECT attname, null_frac, avg_width, n_distinct, most_common_vals FROM pg_stats WHERE tablename = 't_wide' ORDER BY attname;
SELECT array_length(b, 1) AS bounds, b[array_length(b, 1)] > 20 AS past_the_first
FROM (SELECT histogram_bounds::text::int[] AS b FROM pg_stats WHERE tablename = 't_wide' AND attname = 'n') s;
-- spec: parquet-fdw/A sample of one row
SELECT parquet_test_limits(:'parquet_module', NULL, NULL, 1000);
\! "$WIDE_PSQL" -X -q -d "$WIDE_DB" -c "ANALYZE VERBOSE t_wide" 2>&1 | grep -E 'ERROR|rows sampled'
-- spec: parquet-fdw/A sampled row larger than one allocation
-- A tuple of an integer and the same string twice, 24 bytes of its
-- management, 24 of its header, 4, and 5004 for each string with its own
-- header, under a limit of its size and of a byte less.
CREATE FOREIGN TABLE t_twice (i int, s bytea, t text OPTIONS (column 's')) SERVER pq OPTIONS (files :'wide');
SELECT parquet_test_limits(:'parquet_module', NULL, 10060, NULL);
ANALYZE t_twice;
SELECT parquet_test_limits(:'parquet_module', NULL, 10059, NULL);
ANALYZE t_twice;
\echo :LAST_ERROR_SQLSTATE
SELECT parquet_test_limits(:'parquet_module', NULL, NULL, NULL);

DROP TABLE h_eights, h_long;
DROP FOREIGN TABLE t_rows, t_eights, t_long, t_wide, t_twice;
DROP SERVER pq;
DROP FUNCTION parquet_test_injection(), parquet_test_write(text, text),
    parquet_test_limits(text, bigint, bigint, bigint), parquet_test_point(text, text, bool),
    parquet_test_asks(text, int, int), parquet_test_holds(), differ(text, text);
DROP EXTENSION tessera_parquet;
DROP EXTENSION tessera;
