//! `tessera-wide`: the peak memory of a backend that reads Parquet files of
//! wide values, on a PostgreSQL cluster of the tool's own. See its README.
#![forbid(unsafe_code)]

mod files;
mod observe;
mod peak;
mod report;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};

use observe::{Statement, Table};
use report::{Reading, Run};
use tessera_pgtool::{Cluster, ClusterSpec, Pg};

#[derive(Debug, Parser)]
#[command(
    name = "tessera-wide",
    about = "The peak memory of a backend that reads Parquet files of wide values"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Install a release build into PG_CONFIG's PostgreSQL, write the
    /// files that are missing, and run each statement in a backend of its
    /// own, reading the backend's peak memory from the operating system.
    Run(RunArgs),
    /// Print runs side by side from their directories.
    Report {
        /// Run directories, target/bench-runs/wide-<id>.
        #[arg(required = true)]
        dirs: Vec<PathBuf>,
    },
}

#[derive(Debug, Args)]
struct RunArgs {
    /// The worktree whose Tessera is built and installed [default: the
    /// tool's own].
    #[arg(long, value_name = "DIR")]
    source: Option<PathBuf>,
    /// Only the files of these names, such as plain-1MiB [default: all].
    #[arg(long, value_delimiter = ',', value_name = "NAMES")]
    only: Vec<String>,
    /// A file of ClickBench's table hits to run --query over, in place of
    /// the tool's files.
    #[arg(long, value_name = "PATH", requires = "query", conflicts_with = "only")]
    file: Option<PathBuf>,
    /// A query over hits, run with Tessera off and on; may be repeated.
    #[arg(long, value_name = "SQL", requires = "file")]
    query: Vec<String>,
    /// Seconds after which the run stops: what it has not reached is left
    /// out, and it says so.
    #[arg(long, default_value_t = 300, value_name = "SECONDS")]
    deadline: u64,
    /// Port of the cluster's server.
    #[arg(long, default_value_t = 5441)]
    port: u16,
}

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

fn cluster(pg: Pg, runs: &Path, port: u16) -> Cluster {
    let conf = format!(
        "# Written by tessera-wide at every start; changes are lost.
port = {port}
listen_addresses = ''
unix_socket_directories = '/tmp'
shared_preload_libraries = 'tessera, tessera_nodes, tessera_kernels'
jit = off
max_parallel_workers_per_gather = 0
"
    );
    let spec = ClusterSpec {
        name: "wide".into(),
        database: "wide".into(),
        application: "tessera-wide".into(),
        conf_name: "tessera-wide.conf".into(),
        conf,
        port,
        socket_dir: "/tmp".into(),
        initdb_args: vec!["--no-locale".into()],
        extensions: vec!["tessera".into(), "tessera_parquet".into()],
        stop_hint: "pg_ctl stop -D on its data directory".into(),
    };
    Cluster::new(pg, runs, spec)
}

fn run(args: &RunArgs) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(args.deadline);
    let root = root();
    let runs = root.join("target/bench-runs");
    std::fs::create_dir_all(&runs)?;
    let (tables, statements) = match &args.file {
        Some(file) => (
            vec![Table::hits(&root, file)?],
            Statement::of_queries(&args.query),
        ),
        None => (
            Table::wide(&root.join("target/wide-files"), &args.only)?,
            Statement::of_wide_files(),
        ),
    };
    let source = args.source.clone().unwrap_or(root);
    let revision = tessera_pgtool::run::head(&source);
    let pg = Pg::discover()?;
    let postgres = pg.version.clone();
    println!("installing {revision} of {}", source.display());
    let log = runs.join("wide-install.log");
    tessera_pgtool::install_tessera_with(&source, &pg, &log, &[], Some(deadline))?;

    let cluster = cluster(pg, &runs, args.port);
    let mut readings = Vec::new();
    let observed = cluster
        .start()
        .and_then(|_| observe::all(&cluster, &tables, &statements, deadline, &mut readings));
    let stopped = cluster.stop();
    println!(
        "{} of {} statements run",
        readings.len(),
        tables.len() * statements.len()
    );
    if !readings.is_empty() {
        keep(&runs, revision, postgres, readings)?;
    }
    // The statements' error comes first: the stop's may follow from it.
    observed?;
    stopped?;
    Ok(())
}

/// Writes a run's readings into a directory of its own, and prints them.
fn keep(runs: &Path, revision: String, postgres: String, readings: Vec<Reading>) -> Result<()> {
    let id = tessera_pgtool::run::identifier();
    let dir = runs.join(format!("wide-{id}"));
    std::fs::create_dir(&dir)?;
    let run = Run {
        id,
        revision,
        postgres,
        system: std::env::consts::OS.into(),
        readings,
    };
    let path = dir.join("run.json");
    std::fs::write(&path, serde_json::to_string_pretty(&run)?)
        .with_context(|| format!("cannot write {}", path.display()))?;
    print!("{}", report::side_by_side(&[run]));
    println!("kept in {}", dir.display());
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Run(args) => run(&args),
        Command::Report { dirs } => {
            let runs = dirs
                .iter()
                .map(|dir| report::load(dir))
                .collect::<Result<Vec<_>>>()?;
            print!("{}", report::side_by_side(&runs));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<RunArgs, clap::Error> {
        match Cli::try_parse_from(line.split_whitespace())?.command {
            Command::Run(args) => Ok(args),
            Command::Report { .. } => panic!("another command"),
        }
    }

    #[test]
    fn the_arguments_of_a_run() {
        let args =
            parsed("tessera-wide run --source ../base --only plain-1MiB,delta-4MiB").unwrap();
        assert_eq!(args.source, Some("../base".into()));
        assert_eq!(args.only, ["plain-1MiB", "delta-4MiB"]);
        assert_eq!(args.deadline, 300);
        let args = parsed("tessera-wide run --file hits.parquet --query TABLE --query x").unwrap();
        assert_eq!(args.query, ["TABLE", "x"]);
        // A query needs its file, a file its query, and the tool's own
        // files are not run beside it.
        for line in [
            "tessera-wide run --query x",
            "tessera-wide run --file hits.parquet",
            "tessera-wide run --file hits.parquet --query x --only plain-1MiB",
        ] {
            assert!(parsed(line).is_err(), "{line}");
        }
    }
}
