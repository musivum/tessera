//! A small file of `hits`, its groups of each kind the readers tell apart,
//! read by every side.

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;

use arrow_array::{Int16Array, Int64Array, RecordBatch, StringArray, UInt16Array};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use super::*;

const ROWS: i64 = 30_000;
/// Rows that Q39's clause on `IsDownload` fails: whole windows of the
/// clauses, which the columns checked after it are not read for.
const DOWNLOADS: std::ops::Range<i64> = 2_000..6_000;

/// Writes `hits`, of [`ROWS`] rows in three groups: strings wholly in a
/// dictionary in the first, past it in the others; a `NULL` in each column
/// but [`ROW`]; no row of Q39's site in the last group.
fn hits(dir: &tempfile::TempDir) -> PathBuf {
    let path = dir.path().join("hits.parquet");
    let strings = |make: &dyn Fn(i64) -> String, null: i64| {
        Arc::new(StringArray::from_iter(
            (0..ROWS).map(|i| (i % 1_001 != null).then(|| make(i))),
        )) as ArrayRef
    };
    let shorts = |make: &dyn Fn(i64) -> i64, null: i64| {
        Arc::new(Int16Array::from_iter((0..ROWS).map(|i| {
            (i % 1_003 != null).then(|| i16::try_from(make(i)).unwrap())
        }))) as ArrayRef
    };
    // Past the first group each string is its own.
    let own = |i: i64| if i < ROWS / 3 { i % 7 } else { i };
    let batch = RecordBatch::try_from_iter_with_nullable([
        (
            ROW,
            Arc::new(Int64Array::from_iter_values((0..ROWS).map(|i| i * 3))) as ArrayRef,
            false,
        ),
        (
            "Title",
            strings(
                &|i| match i % 11 {
                    0 => format!("Google {}", own(i)),
                    _ => format!("a title {}", own(i)),
                },
                5,
            ),
            true,
        ),
        (
            "EventDate",
            Arc::new(UInt16Array::from_iter((0..ROWS).map(|i| {
                (i % 1_009 != 3).then(|| u16::try_from(15_880 + i % 45).unwrap())
            }))),
            true,
        ),
        (
            "CounterID",
            Arc::new(Int64Array::from_iter((0..ROWS).map(|i| {
                (i % 1_007 != 2).then_some(if i < 20_000 && i % 3 == 0 { 62 } else { 63 })
            }))),
            true,
        ),
        (
            "URL",
            strings(
                &|i| match i % 13 {
                    0 => String::new(),
                    1..=3 => format!("http://www.google.com/{}", own(i)),
                    4 => format!("http://google/{}", own(i)),
                    _ => format!("http://example.com/{}", own(i)),
                },
                7,
            ),
            true,
        ),
        (
            "SearchPhrase",
            strings(
                &|i| {
                    if i % 4 == 0 {
                        format!("phrase {}", own(i))
                    } else {
                        String::new()
                    }
                },
                9,
            ),
            true,
        ),
        (
            "UserID",
            Arc::new(Int64Array::from_iter_values(0..ROWS)),
            true,
        ),
        ("AdvEngineID", shorts(&|i| (i % 50 == 0).into(), 1), true),
        ("ResolutionWidth", shorts(&|i| 1_000 + i % 900, 2), true),
        ("IsRefresh", shorts(&|i| (i % 5 == 0).into(), 3), true),
        ("IsLink", shorts(&|i| (i % 2 == 0).into(), 4), true),
        (
            "IsDownload",
            shorts(&|i| (i % 9 == 0 || DOWNLOADS.contains(&i)).into(), 5),
            true,
        ),
    ])
    .unwrap();
    let props = WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .set_max_row_group_row_count(Some(10_000))
        .set_data_page_size_limit(8_192)
        .set_data_page_row_count_limit(1_500)
        .set_dictionary_page_size_limit(16_384)
        .set_write_batch_size(256)
        .build();
    let mut writer =
        ArrowWriter::try_new(File::create(&path).unwrap(), batch.schema(), Some(props)).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    path
}

#[test]
fn every_way_gives_the_rows_of_the_reference() {
    let dir = tempfile::tempdir().unwrap();
    let path = hits(&dir);
    check(&path, &QUERIES.iter().collect::<Vec<_>>()).unwrap();
    // Each query leaves some rows, and its clauses drop some.
    for query in &QUERIES {
        let rows = reference::read(&path, &[0, 1, 2], query, &[ROW.into()])
            .unwrap()
            .rows;
        assert!(rows > 0, "Q{}", query.number);
        assert_eq!(
            rows == ROWS.unsigned_abs(),
            query.clauses.is_empty(),
            "Q{}",
            query.number
        );
    }
}

#[test]
fn the_order_of_the_clauses_changes_what_our_reader_reads() {
    let dir = tempfile::tempdir().unwrap();
    let file = ParquetFile::open(&hits(&dir)).unwrap();
    let query = &QUERIES[6];
    let mut windows: Vec<u64> = ours::orders(&ours::as_written(query))
        .iter()
        .map(|order| {
            let order: Vec<String> = order.iter().map(|c| (*c).to_string()).collect();
            let ours = ours::Ours::new(&file, query, &query.wanted(&file), &order).unwrap();
            ours.read(&[0, 1, 2], &mut |_| Ok(())).unwrap()
        })
        .collect();
    windows.dedup();
    assert!(windows.len() > 1, "{windows:?}");
}

#[test]
fn the_sides_give_arrays_of_the_same_types() {
    let dir = tempfile::tempdir().unwrap();
    let file = ParquetFile::open(&hits(&dir)).unwrap();
    let query = &QUERIES[3];
    let (wanted, columns) = (query.wanted(&file), ours::as_written(query));
    let views = apache::Views::of(&file).unwrap();
    let mut types = Vec::new();
    for group in 0..3 {
        let mut of_sides = Vec::new();
        let mut note = |batch: &[ArrayRef]| {
            of_sides.push(
                batch
                    .iter()
                    .map(|a| a.data_type().clone())
                    .collect::<Vec<_>>(),
            );
            Ok(())
        };
        let order: Vec<String> = columns.iter().map(|c| (*c).to_string()).collect();
        let ours = ours::Ours::new(&file, query, &wanted, &order).unwrap();
        ours.read(&[group], &mut note).unwrap();
        for way in apache::ways(&columns) {
            let apache = apache::Apache::new(&file, &views, query, &wanted, &way, false).unwrap();
            apache.read(&[group], &mut note).unwrap();
        }
        of_sides.dedup();
        assert_eq!(of_sides.len(), 1, "{of_sides:?}");
        types.extend(of_sides);
    }
    // Through the dictionary in the first group, views in the others.
    assert_ne!(types[0], types[1]);
    assert_eq!(types[1], types[2]);
}

#[test]
fn the_reference_passes_the_rows_of_each_clause() {
    let dir = tempfile::tempdir().unwrap();
    let path = hits(&dir);
    let count = |clauses: &'static [(&'static str, Test)]| {
        let query = Query {
            number: 0,
            clauses,
            wants: &[],
        };
        reference::read(&path, &[0, 1, 2], &query, &[ROW.into()])
            .unwrap()
            .rows
    };
    // The rows of the file, by the rules it is written by.
    let rows = |keep: &dyn Fn(i64) -> bool| (0..ROWS).filter(|i| keep(*i)).count() as u64;
    let date = |i: i64| (i % 1_009 != 3).then_some(15_880 + i % 45);
    let url = |i: i64| i % 1_001 != 7;
    assert_eq!(
        count(&[("CounterID", Test::Eq(62))]),
        rows(&|i| i % 1_007 != 2 && i < 20_000 && i % 3 == 0)
    );
    assert_eq!(
        count(&[("AdvEngineID", Test::Ne(0))]),
        rows(&|i| i % 1_003 != 1 && i % 50 == 0)
    );
    assert_eq!(
        count(&[("EventDate", Test::Ge(15_887))]),
        rows(&|i| date(i).is_some_and(|d| d >= 15_887))
    );
    assert_eq!(
        count(&[("EventDate", Test::Le(15_917))]),
        rows(&|i| date(i).is_some_and(|d| d <= 15_917))
    );
    assert_eq!(
        count(&[("URL", Test::NotEmpty)]),
        rows(&|i| url(i) && i % 13 != 0)
    );
    assert_eq!(
        count(&[("URL", Test::Contains("google"))]),
        rows(&|i| url(i) && (1..=4).contains(&(i % 13)))
    );
    assert_eq!(
        count(&[("URL", Test::Lacks(".google."))]),
        rows(&|i| url(i) && !(1..=3).contains(&(i % 13)))
    );
}

#[test]
fn a_digest_tells_a_row_a_null_and_a_place_apart() {
    let digest = |batches: &[Vec<Option<&str>>]| {
        let mut digest = Digest::new(1);
        for batch in batches {
            digest
                .add(
                    &[Arc::new(StringArray::from(batch.clone())) as ArrayRef],
                    None,
                )
                .unwrap();
        }
        digest
    };
    let names = ["URL".to_string()];
    let one = digest(&[vec![Some("a"), None, Some("")]]);
    digest(&[vec![Some("a")], vec![None, Some("")]])
        .same(&one, &names)
        .unwrap();
    for other in [
        digest(&[vec![Some("a"), None]]),
        digest(&[vec![Some("a"), Some(""), None]]),
        digest(&[vec![Some("a"), Some(""), Some("")]]),
        digest(&[vec![None, Some("a"), Some("")]]),
    ] {
        assert!(other.same(&one, &names).is_err());
    }
}

#[test]
fn the_sample_of_a_small_file_is_the_whole_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = ParquetFile::open(&hits(&dir)).unwrap();
    assert_eq!(pilot::sample(&file).unwrap(), [0, 1, 2]);
}

#[test]
fn the_mean_is_of_the_medians_of_the_queries_asked() {
    let of = [(22, vec![9.0, 2.0, 1.0]), (23, vec![8.0]), (3, vec![100.0])];
    assert_eq!(pilot::mean(&of, &[22, 23]), Some(4.0));
    assert_eq!(pilot::mean(&of, &pilot::GAINS), None);
}

#[test]
fn a_job_counts_each_side_as_often_as_asked() {
    // Linux, and a virtual machine, count no cycles of a process.
    if usage::usage().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = hits(&dir);
    let order = vec!["URL".to_string(), "SearchPhrase".into()];
    let ours = count::Side::Ours { snap: true, order };
    let way = count::Side::Apache(apache::ways(&["URL", "SearchPhrase"]).remove(0));
    let job = count::Job {
        query: 22,
        groups: vec![0, 1, 2],
        sides: vec![ours, way],
        passes: 2,
    };
    let process = count::work(&path, job).unwrap();
    assert_eq!(process.readings.len(), 2);
    for reading in process.readings.iter().flatten() {
        assert_eq!(reading.rows, 2_308);
        assert!(reading.cycles > 0 && reading.instructions > 0);
    }
    assert!(process.readings.iter().all(|readings| readings.len() == 2));
    assert!(process.peak > 0);
}

/// A process of `sides`, each read once in the cycles beside it.
fn counted(sides: Vec<count::Side>, cycles: &[u64]) -> count::Process {
    let of = |cycles| count::Reading {
        cycles,
        instructions: 0,
        seconds: 0.0,
        kernel: 0.0,
        disk: 0,
        rows: 0,
        batches: 0,
    };
    count::Process {
        query: 22,
        sides,
        readings: cycles.iter().map(|cycles| vec![of(*cycles)]).collect(),
        peak: 0,
    }
}

#[test]
fn the_second_count_varies_the_best_of_the_first() {
    let ways = apache::ways(&["URL", "SearchPhrase"]);
    let plain: Vec<_> = ways
        .into_iter()
        .filter(|way| way.kind == apache::Kind::Plain)
        .take(4)
        .collect();
    let side = |k: usize| count::Side::Apache(plain[k].clone());
    let first = counted((0..4).map(side).collect(), &[9, 8, 3, 5]);
    let again = pilot::again(&first);
    assert_eq!(again[..3], [side(2), side(3), side(1)]);
    let of_best: Vec<_> = plain[2]
        .variants()
        .into_iter()
        .map(count::Side::Apache)
        .collect();
    assert!(!of_best.is_empty());
    assert_eq!(again[3..], of_best);
}

#[test]
fn the_readings_of_a_turn_go_back_to_their_sides() {
    let sides: Vec<_> = ["a", "b", "c"]
        .map(|name| count::Side::Ours {
            snap: false,
            order: vec![name.into()],
        })
        .into();
    let cycles_of = |side: &count::Side| 1 + sides.iter().position(|s| s == side).unwrap() as u64;
    for turn in 0..4 {
        let turned = pilot::turned(&sides, turn);
        assert_eq!(turned[0], sides[turn % 3]);
        let cycles: Vec<u64> = turned.iter().map(cycles_of).collect();
        let process = counted(turned, &cycles);
        assert_eq!(pilot::of_turn(&process, turn), [1.0, 2.0, 3.0]);
    }
}
