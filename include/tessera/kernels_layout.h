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
 *
 * Of tessera/table.h and tessera/spill.h the probes give every constant
 * that repeats one of the crates relhash and relspill, and of every struct
 * its size, its alignment and the offset of each field; of a struct C
 * keeps opaque, the size and the alignment alone. So a release of a crate
 * that changes a layout fails the load of the module, not a query. The
 * formulas of tessera/spill.h (a reference to a value, the NULL lanes and
 * the slack of a chunk of columns) are compared by the suite spill, not
 * here. A new constant or struct of these headers takes its place here and
 * in the library's probe.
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
	[TESS_TABLE_LAYOUT_MAX_CHUNKS] = TESS_TABLE_MAX_CHUNKS,
	[TESS_TABLE_LAYOUT_MAX_CHUNK_LEN] = TESS_TABLE_MAX_CHUNK_LEN,
	[TESS_TABLE_LAYOUT_MAX_KEYS] = TESS_TABLE_MAX_KEYS,
	[TESS_TABLE_LAYOUT_PASS_STATE_WORDS] = TESS_TABLE_PASS_STATE_WORDS,
	[TESS_TABLE_LAYOUT_BUILD_COUNTER_WORDS] = TESS_BUILD_COUNTER_WORDS,
	/* The codes of a shared build, */
	[TESS_TABLE_LAYOUT_REST] = TESS_BUILD_BUILD, TESS_BUILD_FLUSH, TESS_BUILD_SIZE, TESS_BUILD_LINK,
	TESS_BUILD_OUTER, TESS_BUILD_PROBE, TESS_BUILD_FREE,
	TESS_BUILD_ATTACH, TESS_BUILD_ARRIVE_AND_WAIT, TESS_BUILD_DO_BUILD, TESS_BUILD_DO_SIZE,
	TESS_BUILD_DO_LINK, TESS_BUILD_DO_PROBE, TESS_BUILD_ARRIVE_AND_DETACH, TESS_BUILD_DETACH,
	TESS_BUILD_DO_FREE, TESS_BUILD_DONE, TESS_BUILD_DO_FLUSH, TESS_BUILD_DO_OUTER,
	TESS_BUILD_DO_ALLOCATE, TESS_BUILD_DO_LOAD,
	TESS_ROUND_ELECT, TESS_ROUND_ALLOCATE, TESS_ROUND_LOAD, TESS_ROUND_PROBE, TESS_ROUND_FREE,
	/* then the structs. */
	sizeof(TessTableKey), _Alignof(TessTableKey),
	offsetof(TessTableKey, kind), offsetof(TessTableKey, column), offsetof(TessTableKey, prepared),
	sizeof(TessTableRef), _Alignof(TessTableRef),
	offsetof(TessTableRef, index), offsetof(TessTableRef, index_len),
	offsetof(TessTableRef, chunks), offsetof(TessTableRef, chunk_lens),
	offsetof(TessTableRef, nchunks),
	sizeof(TessTableStats), _Alignof(TessTableStats),
	offsetof(TessTableStats, struct_size), offsetof(TessTableStats, records),
	offsetof(TessTableStats, buckets), offsetof(TessTableStats, bytes_used),
	offsetof(TessTableStats, region_len),
	sizeof(TessTableRecord), _Alignof(TessTableRecord),
	offsetof(TessTableRecord, struct_size), offsetof(TessTableRecord, hash),
	offsetof(TessTableRecord, null_bits), offsetof(TessTableRecord, keys),
	offsetof(TessTableRecord, payload), offsetof(TessTableRecord, payload_size),
	sizeof(TessTableSumArg), _Alignof(TessTableSumArg),
	offsetof(TessTableSumArg, kind), offsetof(TessTableSumArg, column),
	offsetof(TessTableSumArg, value_at), offsetof(TessTableSumArg, rest),
	sizeof(TessBuildParticipant), _Alignof(TessBuildParticipant),
	sizeof(TessSpillWeights), _Alignof(TessSpillWeights),
	offsetof(TessSpillWeights, start), offsetof(TessSpillWeights, target),
	offsetof(TessSpillWeights, spilled), offsetof(TessSpillWeights, reserve),
	offsetof(TessSpillWeights, resident), offsetof(TessSpillWeights, per_check),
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
	[TESS_SPILL_COLUMNS_PLACE_BITS_VALUE] = TESS_SPILL_COLUMNS_PLACE_BITS,
	[TESS_SPILL_COLUMNS_MAX_WORDS_VALUE] = TESS_SPILL_COLUMNS_MAX_WORDS,
	[TESS_SPILL_COLUMNS_VALUE_BYTE_BITS_VALUE] = TESS_SPILL_VALUE_BYTE_BITS,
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
	/* The codes of a block's kind, then the structs. */
	[TESS_SPILL_SET_REST] = TESS_SPILL_RECORDS, TESS_SPILL_VALUES, TESS_SPILL_COLUMNS,
	sizeof(TessSpillHeader), _Alignof(TessSpillHeader),
	offsetof(TessSpillHeader, kind), offsetof(TessSpillHeader, number),
	offsetof(TessSpillHeader, partition), offsetof(TessSpillHeader, level),
	offsetof(TessSpillHeader, fingerprint), offsetof(TessSpillHeader, len),
	offsetof(TessSpillHeader, packed),
	sizeof(TessSpillShape), _Alignof(TessSpillShape),
	offsetof(TessSpillShape, reserve), offsetof(TessSpillShape, share),
	offsetof(TessSpillShape, min_chunk), offsetof(TessSpillShape, max_chunk),
	offsetof(TessSpillShape, record), offsetof(TessSpillShape, min_partitions),
	offsetof(TessSpillShape, max_partitions),
	sizeof(TessSpillLevel), _Alignof(TessSpillLevel),
	offsetof(TessSpillLevel, expected), offsetof(TessSpillLevel, limit),
	offsetof(TessSpillLevel, shift), offsetof(TessSpillLevel, at_least),
	offsetof(TessSpillLevel, partitions),
	sizeof(TessSpillPlan), _Alignof(TessSpillPlan),
	offsetof(TessSpillPlan, chunk_len), offsetof(TessSpillPlan, words),
	offsetof(TessSpillPlan, partitions), offsetof(TessSpillPlan, shift),
	offsetof(TessSpillPlan, below), offsetof(TessSpillPlan, deeper),
	sizeof(TessSpillWriter), _Alignof(TessSpillWriter),
	sizeof(TessSpillEntry), _Alignof(TessSpillEntry),
	offsetof(TessSpillEntry, offset), offsetof(TessSpillEntry, stored),
	sizeof(TessSpillList), _Alignof(TessSpillList),
	offsetof(TessSpillList, entries), offsetof(TessSpillList, count),
	offsetof(TessSpillList, slots),
	sizeof(TessSpillRange), _Alignof(TessSpillRange),
	offsetof(TessSpillRange, region), offsetof(TessSpillRange, partition),
	offsetof(TessSpillRange, start), offsetof(TessSpillRange, len), offsetof(TessSpillRange, at),
	sizeof(TessSpillStep), _Alignof(TessSpillStep),
	offsetof(TessSpillStep, kind), offsetof(TessSpillStep, nranges), offsetof(TessSpillStep, need),
	offsetof(TessSpillStep, offset), offsetof(TessSpillStep, stored),
	offsetof(TessSpillStep, ranges),
	sizeof(TessSpillReadState), _Alignof(TessSpillReadState),
	sizeof(TessSpillReadStep), _Alignof(TessSpillReadStep),
	offsetof(TessSpillReadStep, kind), offsetof(TessSpillReadStep, pad),
	offsetof(TessSpillReadStep, at), offsetof(TessSpillReadStep, len),
	offsetof(TessSpillReadStep, largest), offsetof(TessSpillReadStep, header),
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
	/* The codes of a route, then the structs. */
	[TESS_JOIN_REST] = TESS_JOIN_ROUTE_PROBE, TESS_JOIN_ROUTE_WRITE, TESS_JOIN_ROUTE_ANSWER,
	sizeof(TessJoinMachine), _Alignof(TessJoinMachine),
	sizeof(TessJoinParams), _Alignof(TessJoinParams),
	offsetof(TessJoinParams, limit), offsetof(TessJoinParams, shape),
	offsetof(TessJoinParams, outer_words), offsetof(TessJoinParams, outer_values),
	offsetof(TessJoinParams, preserve_inner), offsetof(TessJoinParams, unmatched_outer),
	offsetof(TessJoinParams, spare), offsetof(TessJoinParams, page),
	offsetof(TessJoinParams, start), offsetof(TessJoinParams, target),
	offsetof(TessJoinParams, spilled), offsetof(TessJoinParams, resident),
	offsetof(TessJoinParams, tail), offsetof(TessJoinParams, split_room),
	offsetof(TessJoinParams, split_key),
	sizeof(TessJoinHost), _Alignof(TessJoinHost),
	offsetof(TessJoinHost, words), offsetof(TessJoinHost, nwords), offsetof(TessJoinHost, rows),
	offsetof(TessJoinHost, nrows), offsetof(TessJoinHost, total), offsetof(TessJoinHost, outer),
	offsetof(TessJoinHost, nouter), offsetof(TessJoinHost, disk), offsetof(TessJoinHost, ndisk),
	offsetof(TessJoinHost, routes), offsetof(TessJoinHost, nroutes),
	sizeof(TessJoinEvent), _Alignof(TessJoinEvent),
	offsetof(TessJoinEvent, kind), offsetof(TessJoinEvent, side),
	offsetof(TessJoinEvent, partition), offsetof(TessJoinEvent, flag),
	offsetof(TessJoinEvent, held), offsetof(TessJoinEvent, rows), offsetof(TessJoinEvent, estimate),
	offsetof(TessJoinEvent, memory), offsetof(TessJoinEvent, len),
	sizeof(TessJoinBelow), _Alignof(TessJoinBelow),
	offsetof(TessJoinBelow, partition), offsetof(TessJoinBelow, level),
	offsetof(TessJoinBelow, expected), offsetof(TessJoinBelow, limit),
	offsetof(TessJoinBelow, shift), offsetof(TessJoinBelow, spare),
	sizeof(TessJoinAction), _Alignof(TessJoinAction),
	offsetof(TessJoinAction, kind), offsetof(TessJoinAction, partition),
	offsetof(TessJoinAction, pieces), offsetof(TessJoinAction, spare),
	offsetof(TessJoinAction, outer_len), offsetof(TessJoinAction, plan),
	offsetof(TessJoinAction, below),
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
	/* The structs. */
	[TESS_GROUP_REST] = sizeof(TessGroupMachine), _Alignof(TessGroupMachine),
	sizeof(TessGroupParams), _Alignof(TessGroupParams),
	offsetof(TessGroupParams, limit), offsetof(TessGroupParams, shape),
	offsetof(TessGroupParams, merged), offsetof(TessGroupParams, fill),
	offsetof(TessGroupParams, start), offsetof(TessGroupParams, target),
	offsetof(TessGroupParams, spilled), offsetof(TessGroupParams, split_room),
	sizeof(TessGroupHost), _Alignof(TessGroupHost),
	offsetof(TessGroupHost, words), offsetof(TessGroupHost, nwords),
	offsetof(TessGroupHost, records), offsetof(TessGroupHost, nrecords),
	offsetof(TessGroupHost, disk), offsetof(TessGroupHost, ndisk),
	sizeof(TessGroupEvent), _Alignof(TessGroupEvent),
	offsetof(TessGroupEvent, kind), offsetof(TessGroupEvent, partition),
	offsetof(TessGroupEvent, flag), offsetof(TessGroupEvent, spare),
	offsetof(TessGroupEvent, bytes), offsetof(TessGroupEvent, records),
	offsetof(TessGroupEvent, estimate), offsetof(TessGroupEvent, memory),
	offsetof(TessGroupEvent, groups), offsetof(TessGroupEvent, others),
	offsetof(TessGroupEvent, rows),
	sizeof(TessGroupBelow), _Alignof(TessGroupBelow),
	offsetof(TessGroupBelow, partition), offsetof(TessGroupBelow, level),
	offsetof(TessGroupBelow, expected), offsetof(TessGroupBelow, limit),
	offsetof(TessGroupBelow, shift), offsetof(TessGroupBelow, spare),
	sizeof(TessGroupAction), _Alignof(TessGroupAction),
	offsetof(TessGroupAction, kind), offsetof(TessGroupAction, partition),
	offsetof(TessGroupAction, plan), offsetof(TessGroupAction, below),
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
	/* The structs. */
	[TESS_ROWS_REST] = sizeof(TessRowsMachine), _Alignof(TessRowsMachine),
	sizeof(TessRowsParams), _Alignof(TessRowsParams),
	offsetof(TessRowsParams, limit), offsetof(TessRowsParams, shape),
	offsetof(TessRowsParams, fill), offsetof(TessRowsParams, least),
	sizeof(TessRowsHost), _Alignof(TessRowsHost),
	offsetof(TessRowsHost, written), offsetof(TessRowsHost, nwritten),
	sizeof(TessRowsEvent), _Alignof(TessRowsEvent),
	offsetof(TessRowsEvent, kind), offsetof(TessRowsEvent, spare), offsetof(TessRowsEvent, memory),
	offsetof(TessRowsEvent, records),
	sizeof(TessRowsTable), _Alignof(TessRowsTable),
	offsetof(TessRowsTable, partition), offsetof(TessRowsTable, level),
	offsetof(TessRowsTable, shift), offsetof(TessRowsTable, last),
	sizeof(TessRowsAction), _Alignof(TessRowsAction),
	offsetof(TessRowsAction, kind), offsetof(TessRowsAction, level), offsetof(TessRowsAction, plan),
	offsetof(TessRowsAction, table),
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
	/* The structs. */
	[TESS_RUNS_REST] = sizeof(TessRunsMachine), _Alignof(TessRunsMachine),
	sizeof(TessRunsParams), _Alignof(TessRunsParams),
	offsetof(TessRunsParams, limit), offsetof(TessRunsParams, row), offsetof(TessRunsParams, item),
	offsetof(TessRunsParams, chunk), offsetof(TessRunsParams, set_runs),
	offsetof(TessRunsParams, max_merge), offsetof(TessRunsParams, batch_rows),
	offsetof(TessRunsParams, backward),
	sizeof(TessRunsBlocks), _Alignof(TessRunsBlocks),
	offsetof(TessRunsBlocks, rows), offsetof(TessRunsBlocks, fan_in),
	offsetof(TessRunsBlocks, values),
	sizeof(TessRunsEvent), _Alignof(TessRunsEvent),
	offsetof(TessRunsEvent, kind), offsetof(TessRunsEvent, spare), offsetof(TessRunsEvent, memory),
	offsetof(TessRunsEvent, rows), offsetof(TessRunsEvent, limit),
	sizeof(TessRunsPlace), _Alignof(TessRunsPlace),
	offsetof(TessRunsPlace, create), offsetof(TessRunsPlace, partition),
	sizeof(TessRunsAction), _Alignof(TessRunsAction),
	offsetof(TessRunsAction, kind), offsetof(TessRunsAction, first),
	offsetof(TessRunsAction, count), offsetof(TessRunsAction, runs),
	offsetof(TessRunsAction, place),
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
	/* The structs. */
	[TESS_SHARED_REST] = sizeof(TessSharedBuildMachine), _Alignof(TessSharedBuildMachine),
	sizeof(TessSharedBuildParams), _Alignof(TessSharedBuildParams),
	offsetof(TessSharedBuildParams, start), offsetof(TessSharedBuildParams, target),
	offsetof(TessSharedBuildParams, spilled), offsetof(TessSharedBuildParams, limit),
	offsetof(TessSharedBuildParams, max_chunks), offsetof(TessSharedBuildParams, per_check),
	offsetof(TessSharedBuildParams, preserve),
	sizeof(TessSharedBuildHost), _Alignof(TessSharedBuildHost),
	offsetof(TessSharedBuildHost, counters), offsetof(TessSharedBuildHost, spill),
	offsetof(TessSharedBuildHost, nspill), offsetof(TessSharedBuildHost, resident),
	offsetof(TessSharedBuildHost, nresident),
	sizeof(TessSharedBuildEvent), _Alignof(TessSharedBuildEvent),
	offsetof(TessSharedBuildEvent, kind), offsetof(TessSharedBuildEvent, flag),
	offsetof(TessSharedBuildEvent, value), offsetof(TessSharedBuildEvent, spare),
	offsetof(TessSharedBuildEvent, bytes), offsetof(TessSharedBuildEvent, blocks),
	offsetof(TessSharedBuildEvent, index),
	sizeof(TessSharedBuildAction), _Alignof(TessSharedBuildAction),
	offsetof(TessSharedBuildAction, kind), offsetof(TessSharedBuildAction, partition),
	offsetof(TessSharedBuildAction, flag), offsetof(TessSharedBuildAction, spare),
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
