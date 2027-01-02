-- The file of floats written by each side, psql -v out=FILE names it; then
-- duck.py LIBDUCKDB FILE reads it by ten clauses.
LOAD 'tessera_parquet';
CREATE TEMP TABLE f AS
SELECT i, 'NaN'::float8 AS only_nan,
       CASE WHEN i % 2 = 0 THEN 'NaN'::float8 ELSE i END AS some_nan,
       i::float8 AS plain, CASE WHEN i % 3 = 0 THEN 'NaN'::float4 END AS nan_null
FROM generate_series(1, 1000) AS i;
COPY f TO :'out' (FORMAT parquet);
-- PostgreSQL's own answers, in the order of duck.py's clauses.
SELECT count(*) FILTER (WHERE only_nan = 'NaN'), count(*) FILTER (WHERE only_nan > 5),
       count(*) FILTER (WHERE only_nan < 5), count(*) FILTER (WHERE only_nan <> 5),
       count(*) FILTER (WHERE some_nan > 990), count(*) FILTER (WHERE some_nan = 'NaN'),
       count(*) FILTER (WHERE some_nan = 7), count(*) FILTER (WHERE plain > 990),
       count(*) FILTER (WHERE nan_null = 'NaN'), count(*) FILTER (WHERE nan_null > 1)
FROM f;
