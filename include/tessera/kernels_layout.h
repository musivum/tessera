/*
 * Whether the linked Rust kernels lay out the shared structures as these
 * headers do.
 *
 * The C side and the kernels library agree on the sizes and offsets of the
 * structures they pass each other (a row mask, a Datum column, a status, a
 * table key, a sort key, a chunk header) and on a few numbers the C side
 * computes with (the bits of a record reference, the bytes of a chunk's
 * used mark, the offsets of a record's fields, the bytes of a spilled
 * block's header). The library reports them through its layout probes;
 * this check compares every one with the headers. The module that links
 * the library runs it when it loads, so a library built from another
 * source tree is refused instead of corrupting memory, and the tests of
 * the probes run the same check.
 */
#ifndef TESSERA_KERNELS_LAYOUT_H
#define TESSERA_KERNELS_LAYOUT_H

#include "postgres.h"

#include "tessera/kernels.h"
#include "tessera/sort.h"
#include "tessera/spill.h"
#include "tessera/table.h"

/*
 * The table region's header, which only the kernels read: 96 bytes with
 * the format version at offset 8 (crates/tessera-kernels, table/header.rs).
 */
#define TESS_TABLE_REGION_HEADER_SIZE 96
#define TESS_TABLE_REGION_VERSION_OFFSET 8

/* The probes of the library, each a function of a kind. */
typedef enum TessLayoutProbe
{
	/* The versions and the size with functions of their own, by place. */
	TESS_LAYOUT_NUMBERS,
	TESS_LAYOUT_KERNELS,
	TESS_LAYOUT_TABLE,
	TESS_LAYOUT_SORT,
	TESS_LAYOUT_SPILL_COLUMNS,
	TESS_LAYOUT_SPILL_SET,
	TESS_LAYOUT_JOIN,
	TESS_LAYOUT_GROUP,
	TESS_LAYOUT_ROWS,
	TESS_LAYOUT_RUNS,
	TESS_LAYOUT_SHARED_BUILD
} TessLayoutProbe;

/*
 * The headers' value for each kind of a probe, at the kind's place. Kind 0
 * of a probe whose kinds start at 1 is unknown, and its value 0.
 */
static const Size tess_layout_numbers[] = {
	TESS_KERNELS_ABI_VERSION,
	TESS_TABLE_FORMAT_VERSION,
	TESS_SPILL_HEADER_SIZE,
};

static const Size tess_layout_kernels[] = {
	[TESS_PROBE_ROW_MASK_SIZE] = sizeof(TessRowMask),
	[TESS_PROBE_DATUM_COLUMN_SIZE] = sizeof(TessDatumColumn),
	[TESS_PROBE_DATUM_COLUMN_NROWS_OFFSET] = offsetof(TessDatumColumn, nrows),
	[TESS_PROBE_STATUS_SIZE] = sizeof(TessStatus),
	[TESS_PROBE_STATUS_MESSAGE_OFFSET] = offsetof(TessStatus, message),
};

static const Size tess_layout_table[] = {
	[TESS_TABLE_LAYOUT_HEADER_SIZE] = TESS_TABLE_REGION_HEADER_SIZE,
	[TESS_TABLE_LAYOUT_VERSION_OFFSET] = TESS_TABLE_REGION_VERSION_OFFSET,
	[TESS_TABLE_LAYOUT_KEY_SIZE] = sizeof(TessTableKey),
	[TESS_TABLE_LAYOUT_KEY_PREPARED_OFFSET] = offsetof(TessTableKey, prepared),
	[TESS_TABLE_LAYOUT_STATS_SIZE] = sizeof(TessTableStats),
	[TESS_TABLE_LAYOUT_STATS_REGION_LEN_OFFSET] = offsetof(TessTableStats, region_len),
	[TESS_TABLE_LAYOUT_RECORD_SIZE] = sizeof(TessTableRecord),
	[TESS_TABLE_LAYOUT_RECORD_PAYLOAD_OFFSET] = offsetof(TessTableRecord, payload),
	[TESS_TABLE_LAYOUT_REF_SIZE] = sizeof(TessTableRef),
	[TESS_TABLE_LAYOUT_REF_NCHUNKS_OFFSET] = offsetof(TessTableRef, nchunks),
	[TESS_TABLE_LAYOUT_UNIT_BITS] = TESS_TABLE_UNIT_BITS,
	[TESS_TABLE_LAYOUT_SPILL_WEIGHTS_SIZE] = sizeof(TessSpillWeights),
	[TESS_TABLE_LAYOUT_SPILL_WEIGHTS_PER_CHECK_OFFSET] = offsetof(TessSpillWeights, per_check),
	[TESS_TABLE_LAYOUT_CHUNK_HEADER] = TESS_TABLE_CHUNK_HEADER,
	[TESS_TABLE_LAYOUT_RECORD_HASH_OFFSET] = TESS_TABLE_RECORD_HASH_OFFSET,
	[TESS_TABLE_LAYOUT_RECORD_NEXT_OFFSET] = TESS_TABLE_RECORD_NEXT_OFFSET,
	[TESS_TABLE_LAYOUT_RECORD_NULL_BITS_OFFSET] = TESS_TABLE_RECORD_NULL_BITS_OFFSET,
	[TESS_TABLE_LAYOUT_RECORD_SIZE_OFFSET] = TESS_TABLE_RECORD_SIZE_OFFSET,
	[TESS_TABLE_LAYOUT_RECORD_HEADER] = TESS_TABLE_RECORD_HEADER,
	[TESS_TABLE_LAYOUT_KEY_SLOT] = TESS_TABLE_KEY_SLOT,
};

static const Size tess_layout_sort[] = {
	[TESS_SORT_LAYOUT_KEY_SIZE] = sizeof(TessSortKey),
	[TESS_SORT_LAYOUT_KEY_FLAGS_OFFSET] = offsetof(TessSortKey, flags),
};

/*
 * The header of a chunk of columns as the inline readers of
 * tessera/spill.h take it: the row count, the capacity and the stored
 * words, a uint32 each from the start.
 */
static const Size tess_layout_spill_columns[] = {
	[TESS_SPILL_COLUMNS_HEADER_SIZE] = TESS_SPILL_COLUMNS_HEADER,
	[TESS_SPILL_COLUMNS_ROWS_OFFSET] = 0 * sizeof(uint32),
	[TESS_SPILL_COLUMNS_CAPACITY_OFFSET] = 1 * sizeof(uint32),
	[TESS_SPILL_COLUMNS_WORDS_OFFSET] = 2 * sizeof(uint32),
};

static const Size tess_layout_spill_set[] = {
	[TESS_SPILL_SET_WRITER_SIZE] = sizeof(TessSpillWriter),
	[TESS_SPILL_SET_ENTRY_SIZE] = sizeof(TessSpillEntry),
	[TESS_SPILL_SET_LIST_SIZE] = sizeof(TessSpillList),
	[TESS_SPILL_SET_LIST_COUNT_OFFSET] = offsetof(TessSpillList, count),
	[TESS_SPILL_SET_RANGE_SIZE] = sizeof(TessSpillRange),
	[TESS_SPILL_SET_STEP_SIZE] = sizeof(TessSpillStep),
	[TESS_SPILL_SET_STEP_RANGES_OFFSET] = offsetof(TessSpillStep, ranges),
	[TESS_SPILL_SET_READER_SIZE] = sizeof(TessSpillReadState),
	[TESS_SPILL_SET_READ_STEP_SIZE] = sizeof(TessSpillReadStep),
	[TESS_SPILL_SET_READ_STEP_HEADER_OFFSET] = offsetof(TessSpillReadStep, header),
	[TESS_SPILL_SET_SHAPE_SIZE] = sizeof(TessSpillShape),
	[TESS_SPILL_SET_SHAPE_MAX_PARTITIONS_OFFSET] = offsetof(TessSpillShape, max_partitions),
	[TESS_SPILL_SET_LEVEL_SIZE] = sizeof(TessSpillLevel),
	[TESS_SPILL_SET_LEVEL_PARTITIONS_OFFSET] = offsetof(TessSpillLevel, partitions),
	[TESS_SPILL_SET_PLAN_SIZE] = sizeof(TessSpillPlan),
	[TESS_SPILL_SET_PLAN_DEEPER_OFFSET] = offsetof(TessSpillPlan, deeper),
};

/* The machine of a join's spill and what a step of it takes and gives. */
static const Size tess_layout_join[] = {
	[TESS_JOIN_MACHINE_SIZE] = sizeof(TessJoinMachine),
	[TESS_JOIN_PARAMS_SIZE] = sizeof(TessJoinParams),
	[TESS_JOIN_PARAMS_TAIL_OFFSET] = offsetof(TessJoinParams, tail),
	[TESS_JOIN_HOST_SIZE] = sizeof(TessJoinHost),
	[TESS_JOIN_HOST_NROUTES_OFFSET] = offsetof(TessJoinHost, nroutes),
	[TESS_JOIN_EVENT_SIZE] = sizeof(TessJoinEvent),
	[TESS_JOIN_EVENT_MEMORY_OFFSET] = offsetof(TessJoinEvent, memory),
	[TESS_JOIN_ACTION_SIZE] = sizeof(TessJoinAction),
	[TESS_JOIN_ACTION_PLAN_OFFSET] = offsetof(TessJoinAction, plan),
	[TESS_JOIN_ACTION_BELOW_OFFSET] = offsetof(TessJoinAction, below),
	[TESS_JOIN_BELOW_SIZE] = sizeof(TessJoinBelow),
	[TESS_JOIN_BELOW_SHIFT_OFFSET] = offsetof(TessJoinBelow, shift),
	[TESS_JOIN_EVENT_LEN_OFFSET] = offsetof(TessJoinEvent, len),
	[TESS_JOIN_ACTION_OUTER_LEN_OFFSET] = offsetof(TessJoinAction, outer_len),
};

/* The machine of a grouping's spill and what a step of it takes and gives. */
static const Size tess_layout_group[] = {
	[TESS_GROUP_MACHINE_SIZE] = sizeof(TessGroupMachine),
	[TESS_GROUP_PARAMS_SIZE] = sizeof(TessGroupParams),
	[TESS_GROUP_PARAMS_SPLIT_ROOM_OFFSET] = offsetof(TessGroupParams, split_room),
	[TESS_GROUP_HOST_SIZE] = sizeof(TessGroupHost),
	[TESS_GROUP_HOST_NDISK_OFFSET] = offsetof(TessGroupHost, ndisk),
	[TESS_GROUP_EVENT_SIZE] = sizeof(TessGroupEvent),
	[TESS_GROUP_EVENT_ROWS_OFFSET] = offsetof(TessGroupEvent, rows),
	[TESS_GROUP_ACTION_SIZE] = sizeof(TessGroupAction),
	[TESS_GROUP_ACTION_BELOW_OFFSET] = offsetof(TessGroupAction, below),
	[TESS_GROUP_BELOW_SIZE] = sizeof(TessGroupBelow),
	[TESS_GROUP_BELOW_SHIFT_OFFSET] = offsetof(TessGroupBelow, shift),
};

/* The machine of a grouping's rows and what a step of it takes and gives. */
static const Size tess_layout_rows[] = {
	[TESS_ROWS_MACHINE_SIZE] = sizeof(TessRowsMachine),
	[TESS_ROWS_PARAMS_SIZE] = sizeof(TessRowsParams),
	[TESS_ROWS_PARAMS_LEAST_OFFSET] = offsetof(TessRowsParams, least),
	[TESS_ROWS_HOST_SIZE] = sizeof(TessRowsHost),
	[TESS_ROWS_EVENT_SIZE] = sizeof(TessRowsEvent),
	[TESS_ROWS_ACTION_SIZE] = sizeof(TessRowsAction),
	[TESS_ROWS_ACTION_TABLE_OFFSET] = offsetof(TessRowsAction, table),
};

/* The machine of a sort's runs and what a step of it takes and gives. */
static const Size tess_layout_runs[] = {
	[TESS_RUNS_MACHINE_SIZE] = sizeof(TessRunsMachine),
	[TESS_RUNS_PARAMS_SIZE] = sizeof(TessRunsParams),
	[TESS_RUNS_PARAMS_BACKWARD_OFFSET] = offsetof(TessRunsParams, backward),
	[TESS_RUNS_BLOCKS_SIZE] = sizeof(TessRunsBlocks),
	[TESS_RUNS_EVENT_SIZE] = sizeof(TessRunsEvent),
	[TESS_RUNS_ACTION_SIZE] = sizeof(TessRunsAction),
	[TESS_RUNS_ACTION_PLACE_OFFSET] = offsetof(TessRunsAction, place),
	[TESS_RUNS_EVENT_LIMIT_OFFSET] = offsetof(TessRunsEvent, limit),
};

/* The machine of a shared build and what a step of it takes and gives. */
static const Size tess_layout_shared_build[] = {
	[TESS_SHARED_MACHINE_SIZE] = sizeof(TessSharedBuildMachine),
	[TESS_SHARED_PARAMS_SIZE] = sizeof(TessSharedBuildParams),
	[TESS_SHARED_PARAMS_PER_CHECK_OFFSET] = offsetof(TessSharedBuildParams, per_check),
	[TESS_SHARED_HOST_SIZE] = sizeof(TessSharedBuildHost),
	[TESS_SHARED_HOST_NRESIDENT_OFFSET] = offsetof(TessSharedBuildHost, nresident),
	[TESS_SHARED_EVENT_SIZE] = sizeof(TessSharedBuildEvent),
	[TESS_SHARED_ACTION_SIZE] = sizeof(TessSharedBuildAction),
	[TESS_SHARED_EVENT_BYTES_OFFSET] = offsetof(TessSharedBuildEvent, bytes),
};

/* What the library gives for a kind of a probe, 0 for one it does not know. */
static inline Size
tess_layout_ask(TessLayoutProbe probe, int kind)
{
	switch (probe)
	{
		case TESS_LAYOUT_NUMBERS:
			return kind == 0 ? tess_kernels_abi_version() :
				kind == 1 ? tess_table_format_version() :
				kind == 2 ? tess_spill_header_size() : 0;
		case TESS_LAYOUT_KERNELS:
			return tess_kernels_probe((TessKernelsProbe) kind);
		case TESS_LAYOUT_TABLE:
			return tess_table_layout((TessTableLayoutKind) kind);
		case TESS_LAYOUT_SORT:
			return tess_sort_layout((TessSortLayoutKind) kind);
		case TESS_LAYOUT_SPILL_COLUMNS:
			return tess_spill_columns_layout(kind);
		case TESS_LAYOUT_SPILL_SET:
			return tess_spill_set_layout((TessSpillSetLayout) kind);
		case TESS_LAYOUT_JOIN:
			return tess_join_layout((TessJoinLayout) kind);
		case TESS_LAYOUT_GROUP:
			return tess_group_layout((TessGroupLayout) kind);
		case TESS_LAYOUT_ROWS:
			return tess_rows_layout((TessRowsLayout) kind);
		case TESS_LAYOUT_RUNS:
			return tess_runs_layout((TessRunsLayout) kind);
		case TESS_LAYOUT_SHARED_BUILD:
			return tess_shared_build_layout((TessSharedBuildLayout) kind);
	}
	return 0;
}

/* Where a check asks a library for its values: tess_layout_ask, or a test's. */
typedef Size (*TessLayoutAsk) (TessLayoutProbe probe, int kind);

/*
 * True when ask gives the headers' value for every kind of every probe, and
 * 0 for the kind after the last, which the library does not know.
 */
static inline bool
tess_layout_matches(TessLayoutAsk ask)
{
#define TESS_LAYOUT_VALUES(values) {values, lengthof(values)}
	static const struct
	{
		const Size *values;
		int			nkinds;
	}			probes[] = {
		[TESS_LAYOUT_NUMBERS] = TESS_LAYOUT_VALUES(tess_layout_numbers),
		[TESS_LAYOUT_KERNELS] = TESS_LAYOUT_VALUES(tess_layout_kernels),
		[TESS_LAYOUT_TABLE] = TESS_LAYOUT_VALUES(tess_layout_table),
		[TESS_LAYOUT_SORT] = TESS_LAYOUT_VALUES(tess_layout_sort),
		[TESS_LAYOUT_SPILL_COLUMNS] = TESS_LAYOUT_VALUES(tess_layout_spill_columns),
		[TESS_LAYOUT_SPILL_SET] = TESS_LAYOUT_VALUES(tess_layout_spill_set),
		[TESS_LAYOUT_JOIN] = TESS_LAYOUT_VALUES(tess_layout_join),
		[TESS_LAYOUT_GROUP] = TESS_LAYOUT_VALUES(tess_layout_group),
		[TESS_LAYOUT_ROWS] = TESS_LAYOUT_VALUES(tess_layout_rows),
		[TESS_LAYOUT_RUNS] = TESS_LAYOUT_VALUES(tess_layout_runs),
		[TESS_LAYOUT_SHARED_BUILD] = TESS_LAYOUT_VALUES(tess_layout_shared_build),
	};
#undef TESS_LAYOUT_VALUES

	for (int probe = 0; probe < lengthof(probes); probe++)
	{
		int			nkinds = probes[probe].nkinds;

		for (int kind = 0; kind <= nkinds; kind++)
		{
			Size		expected = kind < nkinds ? probes[probe].values[kind] : 0;

			if (ask((TessLayoutProbe) probe, kind) != expected)
				return false;
		}
	}
	return true;
}

/* True when the linked library lays everything out as these headers do. */
static inline bool
tess_kernels_layout_matches(void)
{
	return tess_layout_matches(tess_layout_ask);
}

#endif							/* TESSERA_KERNELS_LAYOUT_H */
