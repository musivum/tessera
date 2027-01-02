import ctypes as C,sys
L=C.CDLL(sys.argv[1]); f=sys.argv[2]
class R(C.Structure): _fields_=[("a",C.c_uint64),("b",C.c_uint64),("c",C.c_uint64),("d",C.c_void_p),("e",C.c_char_p),("i",C.c_void_p)]
L.duckdb_library_version.restype=C.c_char_p; print("duckdb",L.duckdb_library_version().decode())
db,cn=C.c_void_p(),C.c_void_p(); assert L.duckdb_open(None,C.byref(db))==0; assert L.duckdb_connect(db,C.byref(cn))==0
L.duckdb_value_varchar.restype=C.c_char_p; L.duckdb_value_varchar.argtypes=[C.POINTER(R),C.c_uint64,C.c_uint64]
L.duckdb_result_error.restype=C.c_char_p
L.duckdb_row_count.restype=L.duckdb_column_count.restype=C.c_uint64
def q(s):
    r=R()
    if L.duckdb_query(cn,s.encode(),C.byref(r)): print("ERROR",L.duckdb_result_error(C.byref(r)).decode()[:300]); return
    for y in range(L.duckdb_row_count(C.byref(r))): print("  ",[ (lambda v:v.decode() if v is not None else None)(L.duckdb_value_varchar(C.byref(r),x,y)) for x in range(L.duckdb_column_count(C.byref(r)))])
p=f"read_parquet('{f}')"
for s in [f"SELECT path_in_schema, stats_min, stats_max, stats_min_value, stats_max_value FROM parquet_metadata('{f}')",
  f"SELECT count(*), count(only_nan), sum(CASE WHEN isnan(only_nan) THEN 1 ELSE 0 END), count(nan_null) FROM {p}"]+[f"SELECT $${w}$$, count(*) FROM {p} WHERE {w}" for w in
  ("only_nan = 'NaN'::DOUBLE","only_nan > 5","only_nan < 5","only_nan <> 5","some_nan > 990","some_nan = 'NaN'::DOUBLE","some_nan = 7","plain > 990","nan_null = 'NaN'::FLOAT","nan_null > 1")]: print(s[:110] if "WHERE" not in s else "",end=""); q(s)
