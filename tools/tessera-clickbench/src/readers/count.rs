//! The count: one process takes one query, reads it once by each side to
//! warm up, then by each side in turn, and gives what each reading used.

use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tessera_parquet::ParquetFile;

use super::apache::{Apache, Views, Way};
use super::ours::Ours;
use super::usage::usage;
use super::{Give, Query, query};

/// The longest a process runs.
const DEADLINE: Duration = Duration::from_secs(300);

/// A reader set up in one way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Apache(Way),
    /// The recipe over the pages Tessera's reader gives, decompressed by its
    /// own decoder; of no side of the comparison.
    Mixed(Way),
    /// Tessera's, decompressing by the crate `snap` or by its own decoder,
    /// with the clauses' columns in the order they are checked.
    Ours {
        snap: bool,
        order: Vec<String>,
    },
}

/// What a process is asked.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub query: usize,
    pub groups: Vec<usize>,
    /// The sides, read in this order.
    pub sides: Vec<Side>,
    /// How many times each is counted, all in turns.
    pub passes: usize,
}

/// What one reading used and gave.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Reading {
    pub cycles: u64,
    pub instructions: u64,
    pub seconds: f64,
    /// The seconds in the kernel.
    pub kernel: f64,
    /// The bytes read from a disk: none when the file is in the system's
    /// cache.
    pub disk: u64,
    pub rows: u64,
    pub batches: u64,
}

/// A process's answer: the readings of each side, in the job's order, and
/// the most memory it held.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Process {
    pub query: usize,
    pub sides: Vec<Side>,
    pub readings: Vec<Vec<Reading>>,
    pub peak: u64,
}

/// Runs `job` over the file at `path` in a process of its own.
pub fn process(path: &Path, job: &Job) -> Result<Process> {
    let mut child = Command::new(std::env::current_exe()?)
        .args(["readers", "--one", "--file"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot start a process of the count")?;
    let mut stdin = child.stdin.take().context("a process without its input")?;
    stdin.write_all(&serde_json::to_vec(job)?)?;
    drop(stdin);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "the process of Q{} failed: {}",
        job.query,
        output.status
    );
    let process: Process = serde_json::from_slice(&output.stdout)?;
    let mut rows = process.readings.iter().flatten().map(|r| r.rows);
    let first = rows.next().context("a process that read nothing")?;
    ensure!(
        rows.all(|rows| rows == first),
        "the sides of Q{} gave unlike counts of rows",
        job.query
    );
    Ok(process)
}

/// A file open for the sides, its footer parsed.
pub struct Files {
    pub own: ParquetFile,
    snap: ParquetFile,
    /// Of a file that Apache's reader reads.
    views: Option<Views>,
}

/// A side set up for a query.
enum Reader {
    Apache(Apache),
    Ours(Ours),
}

impl Files {
    pub fn open(path: &Path, sides: &[Side]) -> Result<Self> {
        let own = ParquetFile::open(path)?;
        let apaches = |side: &Side| matches!(side, Side::Apache(_) | Side::Mixed(_));
        Ok(Files {
            snap: own.decompressed_by_snap(),
            views: if sides.iter().any(apaches) {
                Some(Views::of(&own)?)
            } else {
                None
            },
            own,
        })
    }

    fn set_up(&self, side: &Side, query: &Query, wanted: &[String]) -> Result<Reader> {
        Ok(match side {
            Side::Ours { snap, order } => {
                let file = if *snap { &self.snap } else { &self.own };
                Reader::Ours(Ours::new(file, query, wanted, order)?)
            }
            Side::Apache(way) | Side::Mixed(way) => {
                let views = self.views.as_ref().context("a side without its views")?;
                let mixed = matches!(side, Side::Mixed(_));
                let file = if mixed { &self.own } else { &self.snap };
                Reader::Apache(Apache::new(file, views, query, wanted, way, mixed)?)
            }
        })
    }

    /// Gives the rows of `groups` that pass the query's clauses, by `side`.
    pub fn read(
        &self,
        side: &Side,
        query: &Query,
        wanted: &[String],
        groups: &[usize],
        give: &mut Give<'_>,
    ) -> Result<()> {
        self.set_up(side, query, wanted)?.read(groups, give)
    }
}

impl Reader {
    fn read(&self, groups: &[usize], give: &mut Give<'_>) -> Result<()> {
        match self {
            Reader::Apache(apache) => apache.read(groups, give),
            Reader::Ours(ours) => ours.read(groups, give).map(drop),
        }
    }
}

/// Does a job in this process.
pub fn work(path: &Path, job: Job) -> Result<Process> {
    let started = Instant::now();
    let files = Files::open(path, &job.sides)?;
    let query = query(job.query)?;
    let wanted = query.wanted(&files.own);
    let mut readings = vec![Vec::with_capacity(job.passes); job.sides.len()];
    for pass in 0..=job.passes {
        for (side, readings) in job.sides.iter().zip(&mut readings) {
            ensure!(
                started.elapsed() < DEADLINE,
                "Q{} passed its time",
                job.query
            );
            let reader = files.set_up(side, query, &wanted)?;
            let reading = counted(|give| reader.read(&job.groups, give))?;
            if pass > 0 {
                readings.push(reading);
            }
        }
    }
    Ok(Process {
        query: job.query,
        sides: job.sides,
        readings,
        peak: usage()?.peak,
    })
}

fn counted(read: impl FnOnce(&mut Give<'_>) -> Result<()>) -> Result<Reading> {
    let (mut rows, mut batches) = (0, 0);
    let from = usage()?;
    let start = Instant::now();
    read(&mut |batch| {
        rows += black_box(batch).first().map_or(0, |array| array.len()) as u64;
        batches += 1;
        Ok(())
    })?;
    let seconds = start.elapsed().as_secs_f64();
    let to = usage()?;
    Ok(Reading {
        cycles: to.cycles - from.cycles,
        instructions: to.instructions - from.instructions,
        seconds,
        kernel: (to.kernel - from.kernel) as f64 / 1e6,
        disk: to.disk - from.disk,
        rows,
        batches,
    })
}

/// The median; of an even number, the mean of the two in the middle.
pub fn median(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut sorted: Vec<f64> = values.into_iter().collect();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => sorted[middle],
        _ => f64::midpoint(sorted[middle - 1], sorted[middle]),
    }
}

/// The three sides of the count: Apache's reader, Tessera's with its own
/// decoder, and Tessera's with `snap`; and the recipe over Tessera's pages,
/// which the count does not take.
pub const A: usize = 0;
pub const B: usize = 1;
pub const C: usize = 2;
pub const D: usize = 3;
pub const LETTERS: [char; 4] = ['A', 'B', 'C', 'D'];

impl Side {
    pub fn letter(&self) -> usize {
        match self {
            Side::Apache(_) => A,
            Side::Mixed(_) => D,
            Side::Ours { snap: false, .. } => B,
            Side::Ours { snap: true, .. } => C,
        }
    }
}

impl Process {
    /// The median of a count over the readings of the side `letter`.
    pub fn of(&self, letter: usize, count: impl Fn(&Reading) -> f64) -> Result<f64> {
        let side = self.sides.iter().position(|side| side.letter() == letter);
        let side = side
            .with_context(|| format!("Q{}: a process without {}", self.query, LETTERS[letter]))?;
        Ok(median(self.readings[side].iter().map(count)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_of_an_even_number_is_between_the_two_in_the_middle() {
        assert_eq!(median([3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median([4.0, 1.0, 3.0, 2.0]), 2.5);
        assert!(median([]).is_nan());
    }
}
