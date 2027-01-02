//! The pilot: on a sample of groups it chooses, for each query, the order
//! of the clauses for Tessera's reader and the best way of each kind of
//! Apache's. Then the finalists are counted over the whole file, the best
//! of Apache's three is frozen, and the gate says whether the full count is
//! worth a run.

use std::path::Path;

use anyhow::{Context, Result, bail};
use tessera_parquet::{ParquetFile, group_stats};

use super::apache::{Kind, ways};
use super::count::{Job, Process, Reading, Side, median, process};
use super::verdict::GAINS;
use super::{Chosen, Query, Test, ours};

/// The groups of the sample.
const SAMPLE: usize = 24;
/// The processes of a query that count the finalists.
const PROCESSES: usize = 3;
/// The kinds of sides, each with a finalist.
const KINDS: usize = 4;
/// How many of a kind go from the crossing to the second count.
const SECOND: usize = 3;

/// The groups of the sample: eight where `URL`, `Title` or `SearchPhrase`
/// is wholly in a dictionary, eight that may hold the site of Q39, and
/// others, each kind spread over the file; fewer where the file has fewer.
pub fn sample(file: &ParquetFile) -> Result<Vec<usize>> {
    let groups = 0..file.groups();
    let strings = ["URL", "Title", "SearchPhrase"]
        .iter()
        .map(|name| ours::mapped(file, name))
        .collect::<Result<Vec<_>>>()?;
    let site = ours::mapped(file, "CounterID")?;
    let test = ours::clause(&site, Test::Eq(62))?;
    let of_site = groups
        .clone()
        .map(|group| {
            Ok(!test.rules_out_group(file, &site, group, false)?
                && !test.rules_out_group(file, &site, group, true)?)
        })
        .collect::<Result<Vec<_>>>()?;
    let in_dictionary = |group: usize| {
        strings
            .iter()
            .any(|column| group_stats(file, column, group).dictionary_only)
    };
    let mut chosen: Vec<usize> = Vec::new();
    let mut take = |most: usize, kind: &dyn Fn(usize) -> bool| {
        let of_kind: Vec<usize> = groups
            .clone()
            .filter(|group| !chosen.contains(group) && kind(*group))
            .collect();
        let count = most.min(of_kind.len()).min(SAMPLE - chosen.len());
        chosen.extend((0..count).map(|i| of_kind[i * of_kind.len() / count]));
    };
    take(SAMPLE / 3, &in_dictionary);
    take(SAMPLE / 3, &|group| of_site[group]);
    take(SAMPLE, &|_| true);
    chosen.sort_unstable();
    Ok(chosen)
}

/// The kinds of a side, of each of which the best is counted over the whole
/// file: Tessera's reader, and the plain reader, the push decoder and the
/// recipe of Apache's.
fn kind(side: &Side) -> usize {
    match side {
        Side::Ours { .. } => 0,
        Side::Apache(way) => match way.kind {
            Kind::Plain | Kind::Whole => 1,
            Kind::Push | Kind::PushCached => 2,
            Kind::Recipe => 3,
        },
    }
}

/// The sides of `process`, those of the fewest cycles first, and of two
/// that tie the one first in the list.
fn best(process: &Process) -> Vec<&Side> {
    let of = |readings: &[Reading]| median(readings.iter().map(|r| r.cycles as f64));
    let mut sides: Vec<(f64, &Side)> = process
        .readings
        .iter()
        .map(|readings| of(readings))
        .zip(&process.sides)
        .collect();
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    sides.into_iter().map(|(_, side)| side).collect()
}

/// Chooses, on the groups `groups`, the finalists of a query: one of each
/// kind, Tessera's reader first. The ways crossed are counted once each,
/// then the best three of a kind, and what varies of its best, three times.
/// Each kind has processes of its own, as only ways of one kind are
/// compared.
pub fn choose(
    path: &Path,
    groups: &[usize],
    query: &Query,
    keep: &mut dyn FnMut(Process) -> Result<()>,
) -> Result<Chosen> {
    let columns = ours::as_written(query);
    let orders = ours::orders(&columns).into_iter().map(|order| Side::Ours {
        snap: true,
        order: order.iter().map(|c| (*c).to_string()).collect(),
    });
    let crossed: Vec<Side> = orders
        .chain(ways(&columns).into_iter().map(Side::Apache))
        .collect();
    let count = |sides: Vec<Side>, passes| {
        let job = Job {
            query: query.number,
            groups: groups.to_vec(),
            sides,
            passes,
        };
        process(path, &job)
    };
    let mut sides = Vec::new();
    for of in 0..KINDS {
        let of_kind = crossed.iter().filter(|side| kind(side) == of).cloned();
        let first = count(of_kind.collect(), 1)?;
        let order = best(&first);
        let mut second: Vec<Side> = order.iter().take(SECOND).copied().cloned().collect();
        if let Some(Side::Apache(way)) = order.first() {
            second.extend(way.variants().into_iter().map(Side::Apache));
        }
        let second = count(second, 3)?;
        sides.extend(best(&second).first().copied().cloned());
        keep(first)?;
        keep(second)?;
    }
    Ok(Chosen {
        query: query.number,
        sides,
    })
}

/// Counts the finalists of a query over the whole file, each process in
/// another order, and freezes Apache's best. Gives the three sides of the
/// count, and the ratio C/A of each process.
pub fn freeze(
    path: &Path,
    groups: &[usize],
    finalists: &Chosen,
    keep: &mut dyn FnMut(Process) -> Result<()>,
) -> Result<(Chosen, Vec<f64>)> {
    let Some((Side::Ours { order, .. }, apaches)) = finalists.sides.split_first() else {
        bail!("Q{}: finalists without Tessera's reader", finalists.query);
    };
    // The cycles of each process, by the finalists' places.
    let mut counted = Vec::new();
    for turn in 0..PROCESSES {
        let mut sides = finalists.sides.clone();
        let count = sides.len();
        sides.rotate_left(turn % count);
        let process = process(
            path,
            &Job {
                query: finalists.query,
                groups: groups.to_vec(),
                sides,
                passes: 1,
            },
        )?;
        let cycles = process.readings.iter().map(|readings| readings[0].cycles);
        let mut cycles: Vec<f64> = cycles.map(|cycles| cycles as f64).collect();
        cycles.rotate_right(turn % count);
        counted.push(cycles);
        keep(process)?;
    }
    let of = |place: usize| median(counted.iter().map(|cycles| cycles[place]));
    let best = (1..=apaches.len())
        .min_by(|a, b| of(*a).total_cmp(&of(*b)))
        .context("finalists without Apache's reader")?;
    let ours = |snap| Side::Ours {
        snap,
        order: order.clone(),
    };
    Ok((
        Chosen {
            query: finalists.query,
            sides: vec![finalists.sides[best].clone(), ours(false), ours(true)],
        },
        counted
            .iter()
            .map(|cycles| cycles[0] / cycles[best])
            .collect(),
    ))
}

/// What the gate says of the ratios C/A of each query: whether the full
/// count is worth a run. None where a query that decides is not counted.
pub fn gate(ratios: &[(usize, Vec<f64>)]) -> Option<(f64, bool)> {
    let mut product = 1.0;
    for gain in GAINS {
        let (_, ratios) = ratios.iter().find(|(query, _)| *query == gain)?;
        product *= median(ratios.iter().copied());
    }
    let mean = product.powf(1.0 / GAINS.len() as f64);
    Some((mean, mean < 1.0))
}
