//! The statements over the files, each in a backend of its own, whose peak
//! is read while it still lives.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use postgres::{Client, SimpleQueryMessage};
use tessera_parquet_testing::wide::Wide;
use tessera_pgtool::Cluster;

use crate::files;
use crate::peak::peak;
use crate::report::Reading;

/// The longest a statement runs.
const TIMEOUT: Duration = Duration::from_secs(300);

/// A foreign table over a file.
pub struct Table {
    /// The file's name, by which the report calls it.
    name: String,
    /// The table's name as SQL gives it.
    sql_name: String,
    /// The statement that creates it, `:'files'` for the file's path.
    create: String,
    path: PathBuf,
    /// What the file holds, where the tool writes it.
    wide: Option<Wide>,
}

impl Table {
    /// The tool's files in `dir`, those named in `only` or every one.
    pub fn wide(dir: &Path, only: &[String]) -> Result<Vec<Table>> {
        let specs = files::specs();
        for name in only {
            let names: Vec<&str> = specs.iter().map(|spec| &*spec.0).collect();
            ensure!(
                names.contains(&&**name),
                "no file {name}: {}",
                names.join(", ")
            );
        }
        std::fs::create_dir_all(dir)?;
        let chosen = specs
            .into_iter()
            .filter(|(name, _)| only.is_empty() || only.contains(name));
        Ok(chosen
            .map(|(name, wide)| Table {
                sql_name: "t".into(),
                create:
                    "CREATE FOREIGN TABLE t (b text) SERVER clickbench OPTIONS (files :'files')"
                        .into(),
                path: dir.join(format!("{name}.parquet")),
                name,
                wide: Some(wide),
            })
            .collect())
    }

    /// ClickBench's table `hits` over `file`.
    pub fn hits(root: &Path, file: &Path) -> Result<Table> {
        let script = root.join("bench/clickbench/create.sql");
        let name = file.file_name().unwrap_or(file.as_os_str());
        Ok(Table {
            name: name.display().to_string(),
            sql_name: "hits".into(),
            create: std::fs::read_to_string(&script)
                .with_context(|| format!("cannot read {}", script.display()))?,
            path: file
                .canonicalize()
                .with_context(|| format!("no file {}", file.display()))?,
            wide: None,
        })
    }

    /// Writes the file if it is missing, and makes the table over it.
    fn make(&self, cluster: &Cluster) -> Result<()> {
        if let Some(wide) = &self.wide {
            files::write_missing(&self.path, wide)?;
        }
        let path = self.path.to_str().context("a path that is not UTF-8")?;
        let literal = format!("'{}'", path.replace('\'', "''"));
        let create = self.create.replace(":'files'", &literal);
        cluster.connect()?.batch_execute(&format!(
            "CREATE SERVER IF NOT EXISTS clickbench FOREIGN DATA WRAPPER tessera_parquet;
             DROP FOREIGN TABLE IF EXISTS {};
             {create}",
            self.sql_name
        ))?;
        Ok(())
    }
}

/// A statement over a table.
pub struct Statement {
    sql: String,
    tessera: bool,
    /// Whether the planner may sort: it would in place of a batch's
    /// grouping, whose cost it takes for the same while the table has no
    /// statistics.
    sort: bool,
}

impl Statement {
    fn new(sql: &str, tessera: bool) -> Statement {
        Statement {
            sql: sql.into(),
            tessera,
            sort: true,
        }
    }

    /// Those over each of the tool's files, a way of taking the strings
    /// each: the wrapper's rows; a batch's bytes, which `length` takes; a
    /// batch's values, which `ascii` does, no function of batches; the
    /// bytes of a grouping; a sample.
    pub fn of_wide_files() -> Vec<Statement> {
        vec![
            Statement::new("SELECT sum(length(b)) FROM t", false),
            Statement::new("SELECT sum(length(b)) FROM t", true),
            Statement::new("SELECT sum(ascii(b)) FROM t", true),
            Statement {
                sort: false,
                ..Statement::new(
                    "SELECT count(*) FROM (SELECT b FROM t GROUP BY b) AS g",
                    true,
                )
            },
            Statement::new("ANALYZE t", true),
        ]
    }

    /// Each query with Tessera off and on.
    pub fn of_queries(queries: &[String]) -> Vec<Statement> {
        let twice = |sql: &String| [false, true].map(|tessera| Statement::new(sql, tessera));
        queries.iter().flat_map(twice).collect()
    }
}

/// Every statement over every table, in turn, until `deadline`: their
/// readings in `readings`, those taken before an error too.
pub fn all(
    cluster: &Cluster,
    tables: &[Table],
    statements: &[Statement],
    deadline: Instant,
    readings: &mut Vec<Reading>,
) -> Result<()> {
    let checks: String = cluster
        .connect()?
        .query_one("SHOW debug_assertions", &[])?
        .get(0);
    ensure!(
        checks == "off",
        "{} is built with assertions, whose checks take memory of their own",
        cluster.pg.pg_config.display()
    );
    for table in tables {
        if Instant::now() >= deadline {
            break;
        }
        table.make(cluster)?;
        for statement in statements {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            let reading = one(cluster, table, statement, left.min(TIMEOUT))?;
            if left < TIMEOUT && reading.canceled() {
                // The run's deadline stopped it, not its own timeout.
                return Ok(());
            }
            let died = reading.peak.is_none();
            readings.push(reading);
            if died {
                await_server(cluster, deadline)?;
            }
        }
    }
    Ok(())
}

/// Waits for the server to take connections again: after a backend that
/// died it ends every other one and recovers.
fn await_server(cluster: &Cluster, deadline: Instant) -> Result<()> {
    loop {
        // Before the first try too: the server may not have seen it yet.
        std::thread::sleep(Duration::from_millis(200));
        match cluster.connect() {
            Ok(_) => return Ok(()),
            Err(error) if Instant::now() >= deadline => {
                return Err(error.context("the server did not recover from a dead backend"));
            }
            Err(_) => {}
        }
    }
}

fn session(cluster: &Cluster, statement: &Statement, timeout: Duration) -> Result<Client> {
    let mut client = cluster.connect()?;
    client.batch_execute(&format!(
        "SET tessera.enable = {}; SET enable_sort = {}; SET statement_timeout = {}",
        statement.tessera,
        statement.sort,
        timeout.as_millis().max(1)
    ))?;
    Ok(client)
}

/// A line of a plan.
fn line(message: &SimpleQueryMessage) -> Option<String> {
    match message {
        SimpleQueryMessage::Row(row) => row.get(0).map(String::from),
        _ => None,
    }
}

fn one(
    cluster: &Cluster,
    table: &Table,
    statement: &Statement,
    timeout: Duration,
) -> Result<Reading> {
    // The plan is taken in another backend, so that the reading holds the
    // statement alone.
    let plan = if statement.sql.starts_with("ANALYZE") {
        Vec::new()
    } else {
        let explain = format!("EXPLAIN (COSTS OFF) {}", statement.sql);
        let mut client = session(cluster, statement, timeout)?;
        let plan = client.simple_query(&explain);
        if client.is_closed() {
            await_server(cluster, Instant::now() + timeout)?;
        }
        // The statement fails the same way below: its reading tells.
        plan.map_or_else(
            |_| Vec::new(),
            |rows| rows.iter().filter_map(line).collect(),
        )
    };
    let mut client = session(cluster, statement, timeout)?;
    let pid: i32 = client.query_one("SELECT pg_backend_pid()", &[])?.get(0);
    let start = Instant::now();
    let error = client
        .simple_query(&statement.sql)
        .err()
        .map(|error| tessera_pgtool::message(&error));
    let seconds = start.elapsed().as_secs_f64();
    // A backend the system killed has no peak to read: the error says so.
    let peak = if client.is_closed() {
        None
    } else {
        Some(peak(pid.try_into()?)?)
    };
    Ok(Reading {
        file: table.name.clone(),
        path: table.path.display().to_string(),
        query: statement.sql.clone(),
        tessera: statement.tessera,
        peak,
        seconds,
        error,
        plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_named_or_every_one() {
        let dir = tempfile::tempdir().unwrap();
        let every = Table::wide(dir.path(), &[]).unwrap();
        assert_eq!(every.len(), files::specs().len());
        let one = Table::wide(dir.path(), &["delta-4MiB".into()]).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].path, dir.path().join("delta-4MiB.parquet"));
        assert!(Table::wide(dir.path(), &["delta".into()]).is_err());
    }

    #[test]
    fn a_query_runs_with_tessera_off_and_on() {
        let statements = Statement::of_queries(&["a".into(), "b".into()]);
        let described: Vec<_> = statements.iter().map(|s| (&*s.sql, s.tessera)).collect();
        assert_eq!(
            described,
            [("a", false), ("a", true), ("b", false), ("b", true)]
        );
    }
}
