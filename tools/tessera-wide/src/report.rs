//! What a run keeps in its directory, `target/bench-runs/wide-<id>/`, and
//! the report of runs side by side.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// A statement in a backend of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    /// The file's name, by which runs are compared, and its path.
    pub file: String,
    pub path: String,
    /// The statement.
    pub query: String,
    /// Whether Tessera was on.
    pub tessera: bool,
    /// The backend's peak memory, in bytes; none where the backend died.
    pub peak: Option<u64>,
    /// The statement's time, for the record: nothing is judged by it.
    pub seconds: f64,
    /// The error, its SQLSTATE first.
    pub error: Option<String>,
    /// The plan's lines; none for a statement without one.
    pub plan: Vec<String>,
}

impl Reading {
    /// Whether the statement was stopped by its timeout.
    pub fn canceled(&self) -> bool {
        self.error
            .as_deref()
            .is_some_and(|error| error.starts_with("57014"))
    }

    /// The peak in MiB, after the SQLSTATE of an error.
    fn cell(&self) -> String {
        match (self.peak.map(|peak| peak >> 20), &self.error) {
            (None, _) => "died".into(),
            (Some(mib), None) => mib.to_string(),
            (Some(mib), Some(error)) => {
                format!("{} {mib}", error.split(':').next().unwrap_or(error))
            }
        }
    }
}

/// run.json.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    /// The revision installed, with `+` where its tree had changes.
    pub revision: String,
    pub postgres: String,
    pub system: String,
    pub readings: Vec<Reading>,
}

pub fn load(dir: &Path) -> Result<Run> {
    let path = dir.join("run.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("cannot parse {}", path.display()))
}

/// A line a statement, in the order the runs took them, and a column a
/// run: the peak in MiB, or the error's SQLSTATE beside it.
pub fn side_by_side(runs: &[Run]) -> String {
    let mut keys: Vec<(&str, &str, bool)> = Vec::new();
    for reading in runs.iter().flat_map(|run| &run.readings) {
        let key = (&*reading.file, &*reading.query, reading.tessera);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let mut text = String::from("Peak memory of the backend, MiB.\n");
    for run in runs {
        let Run {
            id,
            revision,
            postgres,
            system,
            ..
        } = run;
        let _ = writeln!(text, "{id}: {revision}, {postgres}, {system}");
    }
    let _ = write!(text, "{:<18} {:<7}", "file", "tessera");
    for run in runs {
        let _ = write!(text, " {:>16}", run.id);
    }
    text.push_str("  statement\n");
    for (file, query, tessera) in keys {
        let on = if tessera { "on" } else { "off" };
        let _ = write!(text, "{file:<18} {on:<7}");
        for run in runs {
            let reading = run.readings.iter().find(|reading| {
                (&*reading.file, &*reading.query, reading.tessera) == (file, query, tessera)
            });
            let cell = reading.map_or("-".into(), Reading::cell);
            let _ = write!(text, " {cell:>16}");
        }
        let _ = writeln!(text, "  {query}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: &str, readings: Vec<Reading>) -> Run {
        Run {
            id: id.into(),
            revision: "abc+".into(),
            postgres: "PostgreSQL 19".into(),
            system: "linux".into(),
            readings,
        }
    }

    fn reading(query: &str, mib: u64, error: Option<&str>) -> Reading {
        Reading {
            file: "plain".into(),
            path: "/files/plain.parquet".into(),
            query: query.into(),
            tessera: true,
            peak: Some(mib << 20),
            seconds: 1.0,
            error: error.map(String::from),
            plan: vec![],
        }
    }

    #[test]
    fn runs_side_by_side() {
        let failed = Some("XX000: invalid memory alloc request size 1");
        let mut died = reading("group", 0, Some("connection closed"));
        died.peak = None;
        let base = run("one", vec![reading("sum", 5, failed), died]);
        let change = run(
            "two",
            vec![reading("sum", 4100, None), reading("analyze", 260, None)],
        );
        let report = side_by_side(&[base, change]);
        let lines: Vec<Vec<&str>> = report
            .lines()
            .skip(4)
            .map(|line| line.split_whitespace().collect())
            .collect();
        assert_eq!(
            lines,
            [
                vec!["plain", "on", "XX000", "5", "4100", "sum"],
                vec!["plain", "on", "died", "-", "group"],
                vec!["plain", "on", "-", "260", "analyze"],
            ]
        );
    }
}
