//! What a round of the count says, and what two rounds decide, by the mark
//! set before the count.

use std::fmt;

use anyhow::{Context, Result, ensure};
use tessera_pgtool::run::splitmix;

use super::count::{A, B, C, Process, Reading, Side, median};

/// The queries judged for a gain.
pub const GAINS: [usize; 3] = [22, 23, 24];
/// The query with no clause, whose sides should tie.
const CONTROL: usize = 3;
/// The most of C/A for a gain, over [`GAINS`].
const GAIN: f64 = 0.90;
/// The most of C/A for each query.
const LOSS: f64 = 1.05;
/// How far from 1 the control's ratio may be.
const TIE: f64 = 0.03;
/// The orders of the three sides.
pub const ORDERS: [[usize; 3]; 6] = [
    [A, B, C],
    [A, C, B],
    [B, A, C],
    [B, C, A],
    [C, A, B],
    [C, B, A],
];
/// The processes of each order.
pub const OF_ORDER: usize = 2;
const DRAWS: usize = 10_000;
const SEED: u64 = 0x7E55_E2A0_2027_0102;

/// A ratio and the interval it is known within.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ratio {
    pub value: f64,
    pub low: f64,
    pub high: f64,
}

impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.3} [{:.3}, {:.3}]", self.value, self.low, self.high)
    }
}

/// The ratios of a query's processes, [`OF_ORDER`] of each of [`ORDERS`].
#[derive(Debug, Clone)]
pub struct Ratios {
    pub query: usize,
    pub by_order: Vec<Vec<f64>>,
}

/// A round judged by itself: the ratio of each query, and the geometric
/// mean over [`GAINS`], where the round holds them all.
#[derive(Debug, Clone)]
pub struct Round {
    pub queries: Vec<(usize, Ratio)>,
    pub gain: Option<Ratio>,
}

/// The ratios of a count of the side `over` to that of the side `under`, by
/// the processes of a round.
pub fn ratios(
    processes: &[Process],
    over: usize,
    under: usize,
    count: fn(&Reading) -> f64,
) -> Result<Vec<Ratios>> {
    let mut of_queries: Vec<Ratios> = Vec::new();
    for process in processes {
        let query = process.query;
        let at = of_queries.iter().position(|ratios| ratios.query == query);
        let at = at.unwrap_or_else(|| {
            let by_order = vec![Vec::new(); ORDERS.len()];
            of_queries.push(Ratios { query, by_order });
            of_queries.len() - 1
        });
        let sides: Vec<usize> = process.sides.iter().map(Side::letter).collect();
        let order = ORDERS.iter().position(|order| order[..] == sides[..]);
        let order = order.with_context(|| format!("Q{query}: a process of sides {sides:?}"))?;
        let ratio = process.of(over, count)? / process.of(under, count)?;
        of_queries[at].by_order[order].push(ratio);
    }
    Ok(of_queries)
}

/// Judges a round: draws the processes of each query again, with
/// repetition and as many of each order, and takes the interval of the
/// medians and of their mean from the 251st to the 9,750th of the draws.
pub fn judge(round: &[Ratios]) -> Result<Round> {
    for ratios in round {
        ensure!(
            ratios.by_order.len() == ORDERS.len()
                && ratios.by_order.iter().all(|r| r.len() == OF_ORDER),
            "Q{}: not {OF_ORDER} processes of each order",
            ratios.query
        );
    }
    let mean = |medians: &[f64]| {
        let mut product = 1.0;
        for gain in GAINS {
            product *= medians[round.iter().position(|r| r.query == gain)?];
        }
        Some(product.powf(1.0 / GAINS.len() as f64))
    };
    let mut state = SEED;
    let mut drawn = vec![Vec::with_capacity(DRAWS); round.len()];
    let mut means = Vec::with_capacity(DRAWS);
    for _ in 0..DRAWS {
        let medians: Vec<f64> = round
            .iter()
            .map(|ratios| {
                let again = ratios.by_order.iter().flat_map(|of_order| {
                    [(); OF_ORDER]
                        .map(|()| of_order[(splitmix(&mut state) % OF_ORDER as u64) as usize])
                });
                median(again.collect::<Vec<_>>())
            })
            .collect();
        means.extend(mean(&medians));
        for (drawn, median) in drawn.iter_mut().zip(medians) {
            drawn.push(median);
        }
    }
    let ratio = |value: f64, mut drawn: Vec<f64>| {
        drawn.sort_by(f64::total_cmp);
        Ratio {
            value,
            low: drawn[250],
            high: drawn[9_749],
        }
    };
    let medians: Vec<f64> = round
        .iter()
        .map(|ratios| median(ratios.by_order.iter().flatten().copied()))
        .collect();
    Ok(Round {
        gain: mean(&medians).map(|value| ratio(value, means)),
        queries: round
            .iter()
            .zip(medians)
            .zip(drawn)
            .map(|((ratios, value), drawn)| (ratios.query, ratio(value, drawn)))
            .collect(),
    })
}

/// What two rounds decide.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Yes,
    /// What was passed in both rounds.
    No(String),
    Undecided,
    /// Why nothing is judged until the cause is found.
    NotJudged(String),
}

/// Applies the mark to the ratios C/A of two rounds.
pub fn verdict(rounds: &[Round; 2]) -> Result<Verdict> {
    let of = |round: &Round, query: usize| {
        let found = round.queries.iter().find(|(number, _)| *number == query);
        found.map(|(_, ratio)| *ratio)
    };
    let queries: Vec<usize> = super::QUERIES.iter().map(|query| query.number).collect();
    for (at, round) in rounds.iter().enumerate() {
        for query in &queries {
            ensure!(of(round, *query).is_some(), "round {}: no Q{query}", at + 1);
        }
    }
    for (at, round) in rounds.iter().enumerate() {
        if let Some(control) = of(round, CONTROL)
            && (control.value - 1.0).abs() > TIE
        {
            return Ok(Verdict::NotJudged(format!(
                "Q{CONTROL}, which has no clause, is {control} in round {}",
                at + 1
            )));
        }
    }
    let both = |test: &dyn Fn(&Round) -> bool| rounds.iter().all(test);
    if both(&|round| round.gain.is_some_and(|gain| gain.low > GAIN)) {
        return Ok(Verdict::No(format!(
            "the mean over {GAINS:?} is above {GAIN}"
        )));
    }
    for query in &queries {
        if both(&|round| of(round, *query).is_some_and(|ratio| ratio.low > LOSS)) {
            return Ok(Verdict::No(format!("Q{query} is above {LOSS}")));
        }
    }
    let yes = both(&|round| {
        round.gain.is_some_and(|gain| gain.high <= GAIN)
            && round.queries.iter().all(|(_, ratio)| ratio.high <= LOSS)
    });
    Ok(if yes {
        Verdict::Yes
    } else {
        Verdict::Undecided
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round whose queries have these ratios, each process a little off.
    fn round(of: &[(usize, f64)], spread: f64) -> Round {
        let all = super::super::QUERIES.iter().map(|query| {
            let found = of.iter().find(|(number, _)| *number == query.number);
            let value = found.map_or(if query.number == CONTROL { 1.0 } else { 0.8 }, |f| f.1);
            Ratios {
                query: query.number,
                by_order: (0..ORDERS.len())
                    .map(|order| {
                        let off = spread * (order as f64 - 2.5) / 2.5;
                        vec![value * (1.0 - off), value * (1.0 + off)]
                    })
                    .collect(),
            }
        });
        judge(&all.collect::<Vec<_>>()).unwrap()
    }

    fn of(first: &[(usize, f64)], second: &[(usize, f64)], spread: f64) -> Verdict {
        verdict(&[round(first, spread), round(second, spread)]).unwrap()
    }

    #[test]
    fn the_mark_is_applied_to_both_rounds() {
        assert_eq!(of(&[], &[], 0.01), Verdict::Yes);
        // A query lost in one round alone decides nothing.
        let lost = [(28, 1.2)];
        assert_eq!(of(&lost, &[], 0.01), Verdict::Undecided);
        assert_eq!(of(&lost, &[(8, 1.2)], 0.01), Verdict::Undecided);
        let verdict = of(&lost, &lost, 0.01);
        assert!(
            matches!(&verdict, Verdict::No(why) if why.contains("Q28")),
            "{verdict:?}"
        );
        // The mean over the three queries, whatever one of them is.
        let gains = [(22, 0.95), (23, 0.95), (24, 0.95)];
        assert!(matches!(of(&gains, &gains, 0.01), Verdict::No(_)));
        assert_eq!(of(&gains, &[], 0.01), Verdict::Undecided);
        let gains = [(22, 1.0), (23, 0.8), (24, 0.8)];
        assert_eq!(of(&gains, &gains, 0.01), Verdict::Yes);
        // An interval that holds the mark decides nothing.
        let near = [(22, 0.9), (23, 0.9), (24, 0.9)];
        assert_eq!(of(&near, &near, 0.05), Verdict::Undecided);
        let near = [(39, 1.05)];
        assert_eq!(of(&near, &near, 0.05), Verdict::Undecided);
    }

    #[test]
    fn a_control_off_from_one_judges_nothing() {
        for control in [0.96, 1.04] {
            let verdict = of(&[], &[(CONTROL, control)], 0.001);
            assert!(matches!(&verdict, Verdict::NotJudged(why) if why.contains("round 2")));
        }
        assert_eq!(
            of(&[(CONTROL, 1.02)], &[(CONTROL, 0.98)], 0.001),
            Verdict::Yes
        );
    }

    #[test]
    fn a_round_without_its_processes_is_refused() {
        let ratios = |by_order| Ratios {
            query: 22,
            by_order,
        };
        assert!(judge(&[ratios(vec![vec![1.0; 2]; 5])]).is_err());
        assert!(judge(&[ratios(vec![vec![1.0]; 6])]).is_err());
        let one = judge(&[ratios(vec![vec![1.0; 2]; 6])]).unwrap();
        assert_eq!(one.gain, None);
        assert!(verdict(&[one.clone(), one]).is_err());
    }

    #[test]
    fn the_interval_is_of_the_medians_of_the_draws() {
        // Each order has a low and a high process: the median of twelve is
        // between them, and the interval reaches both but not past them.
        let ratios = Ratios {
            query: 22,
            by_order: vec![vec![0.9, 1.1]; ORDERS.len()],
        };
        let (_, ratio) = judge(&[ratios]).unwrap().queries[0];
        assert!((ratio.value - 1.0).abs() < 1e-12);
        assert_eq!((ratio.low, ratio.high), (0.9, 1.1));
    }
}
