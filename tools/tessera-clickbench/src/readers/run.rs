//! The steps of the comparison after the check, each a run that keeps what
//! it read in `readers.json` of a directory of its own: the pilot, the
//! finalists, and a round of the count, which takes what the step before
//! it chose.

use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use tessera_parquet::ParquetFile;
use tessera_pgtool::run;

use super::count::{A, B, C, Job, LETTERS, Process, Reading, Side, median, process};
use super::verdict::{GAINS, OF_ORDER, ORDERS, Ratio, judge, ratios, verdict};
use super::{Chosen, Query, compare, pilot as choice};
use crate::report::RunDir;

/// What a step keeps: what it ran on, every process, and what it chose.
#[derive(Debug, Serialize, Deserialize)]
struct Record {
    step: String,
    file: String,
    bytes: u64,
    /// The groups read.
    groups: Vec<usize>,
    /// The commit, with `+` when the tree had changes.
    head: String,
    started: String,
    power: String,
    load: String,
    processes: Vec<Process>,
    /// In a round, a process for each query and side alone, whose peak is
    /// the side's own.
    #[serde(default)]
    alone: Vec<Process>,
    /// The finalists of a pilot; of the others, the sides of the count.
    #[serde(default)]
    chosen: Vec<Chosen>,
}

/// A step that runs, and the directory it keeps its record in.
struct Step {
    dir: RunDir,
    record: Record,
}

impl Step {
    fn start(
        root: &Path,
        runs: &Path,
        step: &str,
        file: &Path,
        groups: Vec<usize>,
    ) -> Result<Self> {
        let record = Record {
            step: step.into(),
            file: file.display().to_string(),
            bytes: fs::metadata(file)?.len(),
            groups,
            head: run::head(root),
            started: run::output("date", &["+%Y-%m-%d %H:%M:%S"], root),
            power: run::power(root),
            load: run::load_average(root),
            processes: Vec::new(),
            alone: Vec::new(),
            chosen: Vec::new(),
        };
        let dir = RunDir::create(runs)?;
        println!("{step}: {}", dir.path.display());
        Ok(Step { dir, record })
    }

    /// Keeps the record as it stands, so that a run cut short leaves what
    /// it read.
    fn save(&self) -> Result<()> {
        self.dir
            .write("readers.json", &serde_json::to_string(&self.record)?)
    }

    fn keep(&mut self, process: Process) -> Result<()> {
        self.record.processes.push(process);
        self.save()
    }

    /// Prints `text` and keeps it beside the record.
    fn say(&self, text: &str) -> Result<()> {
        print!("{text}");
        self.dir.write("readers.txt", text)
    }
}

/// The record of a step at `path`, a run's directory, of the step `step`.
fn load(path: &Path, step: &str) -> Result<Record> {
    let path = path.join("readers.json");
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let record: Record =
        serde_json::from_str(&text).with_context(|| format!("cannot parse {}", path.display()))?;
    ensure!(
        record.step == step,
        "{} is of the step {}, not {step}",
        path.display(),
        record.step
    );
    Ok(record)
}

/// Does the job given on the standard input, in this process, and prints
/// its answer.
pub fn work(file: &Path) -> Result<()> {
    let mut job = String::new();
    std::io::stdin().read_to_string(&mut job)?;
    let process = super::count::work(file, serde_json::from_str(&job)?)?;
    println!("{}", serde_json::to_string(&process)?);
    Ok(())
}

/// Chooses the finalists of each query on the sample of groups.
pub fn pilot(root: &Path, runs: &Path, file: &Path, queries: &[&Query]) -> Result<()> {
    let groups = choice::sample(&ParquetFile::open(file)?)?;
    let mut step = Step::start(root, runs, "pilot", file, groups.clone())?;
    let mut text = format!("the groups {groups:?}\n");
    for query in queries {
        let chosen = choice::choose(file, &groups, query, &mut |process| step.keep(process))?;
        for side in &chosen.sides {
            writeln!(text, "Q{}: {}", query.number, serde_json::to_string(side)?)?;
        }
        step.record.chosen.push(chosen);
        step.save()?;
    }
    step.say(&text)
}

fn of_query(of_pilot: &[Chosen], number: usize) -> Result<&Chosen> {
    of_pilot
        .iter()
        .find(|chosen| chosen.query == number)
        .with_context(|| format!("Q{number} is not in the pilot"))
}

/// Compares the rows of the finalists of the pilot in the directory `pilot`
/// with the reference's over the whole file, counts them there, freezes the
/// way of Apache's reader for each query, and says what the gate says.
pub fn finalists(
    root: &Path,
    runs: &Path,
    file: &Path,
    queries: &[&Query],
    pilot: &Path,
) -> Result<()> {
    let of_pilot = load(pilot, "pilot")?.chosen;
    let groups: Vec<usize> = (0..ParquetFile::open(file)?.groups()).collect();
    let mut step = Step::start(root, runs, "finalists", file, groups.clone())?;
    let mut text = String::new();
    let mut of_queries = Vec::new();
    for query in queries {
        let number = query.number;
        let finalists = of_query(&of_pilot, number)?;
        // Tessera's reader with its own decoder is counted in the rounds.
        let mut checked = finalists.sides.clone();
        if let Some(Side::Ours { order, .. }) = finalists.sides.first() {
            checked.push(Side::Ours {
                snap: false,
                order: order.clone(),
            });
        }
        compare(file, &groups, query, &checked)?;
        let (chosen, ratios) =
            choice::freeze(file, &groups, finalists, &mut |process| step.keep(process))?;
        writeln!(
            text,
            "Q{number}: C/A {:.3}, of {ratios:.3?}; A {}",
            median(ratios.iter().copied()),
            serde_json::to_string(&chosen.sides[A])?
        )?;
        of_queries.push((number, ratios));
        step.record.chosen.push(chosen);
        step.save()?;
    }
    if let Some((mean, passed)) = choice::gate(&of_queries) {
        writeln!(
            text,
            "the gate: C/A is {mean:.3} over {GAINS:?}: {}",
            if passed {
                "the full count is worth a run"
            } else {
                "stopped at the pilot"
            }
        )?;
    }
    step.say(&text)
}

/// Counts over the whole file the recipe over Tessera's pages beside the
/// recipe and Tessera's reader with its own decoder, as the pilot in the
/// directory `pilot` chose them, and the peak of each side alone.
pub fn mixed(
    root: &Path,
    runs: &Path,
    file: &Path,
    queries: &[&Query],
    pilot: &Path,
) -> Result<()> {
    let of_pilot = load(pilot, "pilot")?.chosen;
    let groups: Vec<usize> = (0..ParquetFile::open(file)?.groups()).collect();
    let mut step = Step::start(root, runs, "mixed", file, groups.clone())?;
    let mut text =
        String::from("G cycles and the peak in MB of B, the recipe and D; then ratios of cycles\n");
    // D over the recipe, D over B, and the recipe over B.
    const RATIOS: [(&str, usize, usize); 3] =
        [("D/recipe", 2, 1), ("D/B", 2, 0), ("recipe/B", 1, 0)];
    let mut of_ratios = [const { Vec::new() }; RATIOS.len()];
    for query in queries {
        let number = query.number;
        let chosen = choice::mixed(of_query(&of_pilot, number)?)?;
        compare(file, &groups, query, &chosen.sides)?;
        let cycles = choice::in_turns(file, &groups, &chosen, &mut |process| step.keep(process))?;
        let mut peaks = Vec::new();
        for side in &chosen.sides {
            let job = Job {
                query: number,
                groups: groups.clone(),
                sides: vec![side.clone()],
                passes: 1,
            };
            let alone = process(file, &job)?;
            peaks.push(alone.peak >> 20);
            step.record.alone.push(alone);
            step.save()?;
        }
        let of: Vec<f64> = (0..chosen.sides.len())
            .map(|side| median(cycles.iter().map(|of| of[side])) / 1e9)
            .collect();
        write!(text, "Q{number:<3} {of:7.3?}  {peaks:4?}")?;
        for ((name, side, over), of_ratio) in RATIOS.iter().zip(&mut of_ratios) {
            let ratios: Vec<f64> = cycles.iter().map(|of| of[*side] / of[*over]).collect();
            write!(
                text,
                "  {name} {:.3} of {ratios:.3?}",
                median(ratios.iter().copied())
            )?;
            of_ratio.push((number, ratios));
        }
        text.push('\n');
        step.record.chosen.push(chosen);
        step.save()?;
    }
    let numbers: Vec<usize> = queries.iter().map(|query| query.number).collect();
    for over in [&GAINS[..], &numbers] {
        for ((name, ..), of_ratio) in RATIOS.iter().zip(&of_ratios) {
            if let Some(mean) = choice::mean(of_ratio, over) {
                writeln!(text, "the mean of {name} over {over:?}: {mean:.3}")?;
            }
        }
    }
    step.say(&text)
}

/// A round of the count, with the sides frozen in the directory `frozen`.
pub fn count(
    root: &Path,
    runs: &Path,
    file: &Path,
    queries: &[&Query],
    frozen: &Path,
) -> Result<()> {
    let of_finalists = load(frozen, "finalists")?.chosen;
    let chosen = queries
        .iter()
        .map(|query| {
            let found = of_finalists.iter().find(|c| c.query == query.number);
            found
                .cloned()
                .with_context(|| format!("Q{} has no frozen sides", query.number))
        })
        .collect::<Result<Vec<_>>>()?;
    let groups: Vec<usize> = (0..ParquetFile::open(file)?.groups()).collect();
    let mut step = Step::start(root, runs, "count", file, groups.clone())?;
    step.record.chosen.clone_from(&chosen);
    let job = |of: &Chosen, sides: &[usize], passes| Job {
        query: of.query,
        groups: groups.clone(),
        sides: sides.iter().map(|side| of.sides[*side].clone()).collect(),
        passes,
    };
    // The queries in turns, so that a drift of the machine falls on each.
    for turn in 0..ORDERS.len() * OF_ORDER {
        for of in &chosen {
            step.keep(process(file, &job(of, &ORDERS[turn % ORDERS.len()], 1))?)?;
        }
    }
    for of in &chosen {
        for side in [A, B, C] {
            let alone = process(file, &job(of, &[side], 1))?;
            step.record.alone.push(alone);
            step.save()?;
        }
    }
    let text = table(&step.record)?;
    step.say(&text)
}

/// Prints the rounds in the directories `rounds` again, and the verdict
/// where they are two.
pub fn report(rounds: &[PathBuf]) -> Result<()> {
    let rounds = rounds
        .iter()
        .map(|round| load(round, "count"))
        .collect::<Result<Vec<_>>>()?;
    for round in &rounds {
        print!("{}", table(round)?);
    }
    let [first, second] = &rounds[..] else {
        return Ok(());
    };
    if serde_json::to_string(&first.chosen)? != serde_json::to_string(&second.chosen)? {
        bail!("the two rounds count other sides");
    }
    let judged = [
        judge(&ratios(&first.processes, C, A, CYCLES)?)?,
        judge(&ratios(&second.processes, C, A, CYCLES)?)?,
    ];
    println!("the verdict: {:?}", verdict(&judged)?);
    Ok(())
}

const CYCLES: fn(&Reading) -> f64 = |reading| reading.cycles as f64;
const INSTRUCTIONS: fn(&Reading) -> f64 = |reading| reading.instructions as f64;

/// The table of a round: the ratios with their intervals, and beside them
/// what each side used, by the medians of its processes.
fn table(round: &Record) -> Result<String> {
    let mut text = format!(
        "{} at {}, {}, {}\nratios of cycles, [the interval]; of instructions; then A B C\n",
        round.started, round.head, round.power, round.load
    );
    let of_cycles = judge(&ratios(&round.processes, C, A, CYCLES)?)?;
    let own = judge(&ratios(&round.processes, B, A, CYCLES)?)?;
    let work = judge(&ratios(&round.processes, C, A, INSTRUCTIONS)?)?;
    let ratios = |ca: &Ratio, ba: &Ratio, work: &Ratio| {
        format!("C/A {ca}  B/A {ba}  instructions C/A {:.3}", work.value)
    };
    for (((number, ca), (_, ba)), (_, of_work)) in of_cycles
        .queries
        .iter()
        .zip(&own.queries)
        .zip(&work.queries)
    {
        writeln!(text, "Q{number:<3} {}", ratios(ca, ba, of_work))?;
        let processes = || round.processes.iter().filter(|p| p.query == *number);
        let sides = |count: fn(&Reading) -> f64| -> Result<[f64; 3]> {
            let mut of_sides = [0.0; 3];
            for (side, of_side) in of_sides.iter_mut().enumerate() {
                let counts = processes().map(|process| process.of(side, count));
                *of_side = median(counts.collect::<Result<Vec<_>>>()?);
            }
            Ok(of_sides)
        };
        let peaks: Vec<u64> = [A, B, C]
            .iter()
            .filter_map(|side| {
                let alone = |p: &&Process| p.query == *number && p.sides[0].letter() == *side;
                round.alone.iter().find(alone).map(|p| p.peak >> 20)
            })
            .collect();
        let disk = processes().flat_map(|p| p.readings.iter().flatten().map(|r| r.disk));
        writeln!(
            text,
            "     seconds {:.2?}, in the kernel {:.2?}, batches {:.0?}, rows {:.0}, peak MB {peaks:?}, \
             most read from a disk {} MB",
            sides(|r| r.seconds)?,
            sides(|r| r.kernel)?,
            sides(|r| r.batches as f64)?,
            sides(|r| r.rows as f64)?[A],
            disk.max().unwrap_or(0) >> 20
        )?;
    }
    if let (Some(ca), Some(ba), Some(work)) = (of_cycles.gain, own.gain, work.gain) {
        writeln!(text, "the mean over {GAINS:?}: {}", ratios(&ca, &ba, &work))?;
    }
    for chosen in &round.chosen {
        for (letter, side) in LETTERS.iter().zip(&chosen.sides) {
            writeln!(
                text,
                "Q{} {letter}: {}",
                chosen.query,
                serde_json::to_string(side)?
            )?;
        }
    }
    Ok(text)
}
