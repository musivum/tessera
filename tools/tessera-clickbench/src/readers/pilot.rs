//! The pilot: on a sample of groups it chooses, for each query, the order
//! of the clauses for Tessera's reader and the best way of each kind of
//! Apache's. Then the finalists are counted over the whole file, and the
//! best of Apache's three is named.

use std::path::Path;

use anyhow::{Context, Result, bail};
use tessera_parquet::{ParquetFile, group_stats};

use super::apache::{Kind, ways};
use super::count::{Job, Process, Reading, Side, median, process};
use super::{Chosen, Query, Test, compare, ours};

/// The queries judged for a gain.
pub const GAINS: [usize; 3] = [22, 23, 24];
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
        Side::Apache(way) | Side::Mixed(way) => match way.kind {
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

/// The sides of a kind counted a second time: the best of its first count,
/// and of the best one of Apache's what varies.
pub fn again(first: &Process) -> Vec<Side> {
    let order = best(first);
    let mut sides: Vec<Side> = order.iter().take(SECOND).copied().cloned().collect();
    if let Some(Side::Apache(way)) = order.first() {
        sides.extend(way.variants().into_iter().map(Side::Apache));
    }
    sides
}

/// Chooses, on the groups `groups`, the finalists of a query: one of each
/// kind, Tessera's reader first. The ways crossed are counted once each,
/// then the best three of a kind, and what varies of its best, three times,
/// once their rows are found the same as the reference's. Each kind has
/// processes of its own, as only ways of one kind are compared.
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
        let second = again(&first);
        compare(path, groups, query, &second)?;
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

/// The sides in the order of the turn `turn`.
pub fn turned(sides: &[Side], turn: usize) -> Vec<Side> {
    let count = sides.len();
    let mut sides = sides.to_vec();
    sides.rotate_left(turn % count);
    sides
}

/// The cycles of each side of a process of the turn `turn`, in the sides'
/// order before [`turned`].
pub fn of_turn(process: &Process, turn: usize) -> Vec<f64> {
    let cycles = process.readings.iter().map(|readings| readings[0].cycles);
    let mut cycles: Vec<f64> = cycles.map(|cycles| cycles as f64).collect();
    cycles.rotate_right(turn % process.sides.len());
    cycles
}

/// Counts the sides chosen for a query in three processes, each in another
/// order, and gives the cycles of each process by the sides' places.
pub fn in_turns(
    path: &Path,
    groups: &[usize],
    chosen: &Chosen,
    keep: &mut dyn FnMut(Process) -> Result<()>,
) -> Result<Vec<Vec<f64>>> {
    let mut counted = Vec::new();
    for turn in 0..PROCESSES {
        let process = process(
            path,
            &Job {
                query: chosen.query,
                groups: groups.to_vec(),
                sides: turned(&chosen.sides, turn),
                passes: 1,
            },
        )?;
        counted.push(of_turn(&process, turn));
        keep(process)?;
    }
    Ok(counted)
}

/// The sides of the count of the recipe over Tessera's pages, by what the
/// pilot chose for a query: Tessera's reader with its own decoder, the
/// recipe, and the recipe over Tessera's pages.
pub fn mixed(finalists: &Chosen) -> Result<Chosen> {
    let recipe = finalists.sides.iter().find_map(|side| match side {
        Side::Apache(way) if way.kind == Kind::Recipe => Some(way.clone()),
        _ => None,
    });
    let (Some(Side::Ours { order, .. }), Some(recipe)) = (finalists.sides.first(), recipe) else {
        bail!("Q{}: finalists without a reader", finalists.query);
    };
    Ok(Chosen {
        query: finalists.query,
        sides: vec![
            Side::Ours {
                snap: false,
                order: order.clone(),
            },
            Side::Apache(recipe.clone()),
            Side::Mixed(recipe),
        ],
    })
}

/// Counts the finalists of a query over the whole file, each process in
/// another order. Gives Apache's best, and the ratio of Tessera's reader to
/// it in each process.
pub fn freeze(
    path: &Path,
    groups: &[usize],
    finalists: &Chosen,
    keep: &mut dyn FnMut(Process) -> Result<()>,
) -> Result<(Chosen, Vec<f64>)> {
    let Some((Side::Ours { .. }, apaches)) = finalists.sides.split_first() else {
        bail!("Q{}: finalists without Tessera's reader", finalists.query);
    };
    let counted = in_turns(path, groups, finalists, keep)?;
    let of = |place: usize| median(counted.iter().map(|cycles| cycles[place]));
    let best = (1..=apaches.len())
        .min_by(|a, b| of(*a).total_cmp(&of(*b)))
        .context("finalists without Apache's reader")?;
    Ok((
        Chosen {
            query: finalists.query,
            sides: vec![finalists.sides[best].clone()],
        },
        counted
            .iter()
            .map(|cycles| cycles[0] / cycles[best])
            .collect(),
    ))
}

/// The geometric mean over `queries` of the medians of their ratios; none
/// where one of them is not counted.
pub fn mean(ratios: &[(usize, Vec<f64>)], queries: &[usize]) -> Option<f64> {
    let mut product = 1.0;
    for asked in queries {
        let (_, ratios) = ratios.iter().find(|(query, _)| query == asked)?;
        product *= median(ratios.iter().copied());
    }
    Some(product.powf(1.0 / queries.len() as f64))
}
