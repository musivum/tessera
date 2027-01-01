//! Immutable source snapshots and compatibility checks. Never checks out a branch
//! or stages files. Generated snapshots, logs and results stay in the run directory.

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn output(command: &mut Command) -> Result<Vec<u8>> {
    // A script written a moment ago may be busy for an instant: a child
    // another thread forked between the file's open and its close still
    // holds it for writing until it execs (ETXTBSY, seen in the tests on
    // Linux). Wait and try again, up to half a second.
    let mut attempts = 0;
    let output = loop {
        match command.output() {
            Err(error)
                if error.kind() == std::io::ErrorKind::ExecutableFileBusy && attempts < 50 =>
            {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            result => break result.with_context(|| format!("cannot start {command:?}"))?,
        }
    };
    ensure!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

pub fn text(command: &mut Command) -> Result<String> {
    Ok(String::from_utf8(output(command)?)?.trim().to_owned())
}

pub fn files(root: &Path) -> Result<Vec<PathBuf>> {
    fn walk(root: &Path, dir: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            ensure!(
                !kind.is_symlink(),
                "snapshot contains a symlink: {}",
                entry.path().display()
            );
            if kind.is_dir() {
                if entry.file_name() != "target" && entry.file_name() != ".git" {
                    walk(root, &entry.path(), paths)?;
                }
            } else {
                ensure!(
                    kind.is_file(),
                    "not a regular file: {}",
                    entry.path().display()
                );
                paths.push(entry.path().strip_prefix(root)?.to_owned());
            }
        }
        Ok(())
    }
    let mut paths = Vec::new();
    walk(root, root, &mut paths)?;
    paths.sort();
    Ok(paths)
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The crates Tessera takes from the repository relblocks, by way of
/// crates.io, each in its folder under `crates/` there.
const RELBLOCKS: [&str; 3] = ["relhash", "relspill", "relkernels"];

#[derive(Serialize)]
pub struct Snapshot {
    /// The commit, `WORKTREE@` before it for the files as they were, and
    /// that of the checkout of relblocks the side is built over.
    pub revision: String,
    pub source_sha256: String,
    pub compatibility: BTreeMap<PathBuf, String>,
    pub directory: PathBuf,
}

/// Whether a file decides how the benchmarks build, so that two sides
/// that differ in it are not comparable: the manifests, the toolchain,
/// Cargo's configuration and the benchmark programs. Of the files in a
/// `.cargo` directory Cargo reads only `config.toml`, or `config` by its
/// older name; the others, such as cargo-mutants' configurations, no
/// build reads.
fn shapes_build(name: &str) -> bool {
    let cargo_config = ["config.toml", "config"].iter().any(|file| {
        name.strip_suffix(file)
            .is_some_and(|directory| directory == ".cargo/" || directory.ends_with("/.cargo/"))
    });
    name.ends_with("Cargo.toml")
        || name.ends_with("Cargo.lock")
        || name == "rust-toolchain"
        || name == "rust-toolchain.toml"
        || cargo_config
        || (name.starts_with("crates/tessera-capi/benches/") && name.ends_with(".rs"))
}

/// The files of a build that two sides may differ in, when the comparison
/// asks for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BuildFiles {
    /// The manifests and the lock files.
    Manifests,
    /// The sources of the benchmark programs.
    Benchmarks,
}

impl BuildFiles {
    fn hold(self, path: &Path) -> bool {
        match self {
            Self::Manifests => path.ends_with("Cargo.toml") || path.ends_with("Cargo.lock"),
            Self::Benchmarks => path.extension().is_some_and(|extension| extension == "rs"),
        }
    }
}

fn copy_files(source: &Path, destination: &Path, paths: &[PathBuf]) -> Result<()> {
    for path in paths {
        ensure!(
            path.is_relative()
                && path
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_))),
            "invalid source path"
        );
        let from = source.join(path);
        ensure!(
            fs::symlink_metadata(&from)?.is_file(),
            "not a regular source file: {}",
            from.display()
        );
        let to = destination.join(path);
        fs::create_dir_all(to.parent().context("a snapshot file without a directory")?)?;
        fs::copy(&from, &to).with_context(|| format!("cannot snapshot {}", from.display()))?;
    }
    Ok(())
}

/// Copies the files `git ls-files` lists with `kinds`, as they are on disk.
fn copy_listed(repo: &Path, directory: &Path, kinds: &[&str]) -> Result<()> {
    let list = output(
        Command::new("git")
            .current_dir(repo)
            .args(["ls-files", "-z"])
            .args(kinds),
    )?;
    let mut paths = Vec::new();
    for path in list.split(|&b| b == 0).filter(|p| !p.is_empty()) {
        let path = PathBuf::from(std::str::from_utf8(path).context("non-UTF-8 source path")?);
        // Missing tracked files represent unstaged deletions, not snapshot errors.
        match fs::symlink_metadata(repo.join(&path)) {
            Ok(_) => paths.push(path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    paths.sort();
    paths.dedup();
    copy_files(repo, directory, &paths)
}

/// Copies the tracked files of a checkout of relblocks, as they are on
/// disk, under `relblocks/` of a snapshot; the checkout's revision.
fn take_checkout(checkout: &Path, snapshot: &Path) -> Result<String> {
    let revision = text(Command::new("git").current_dir(checkout).args([
        "describe",
        "--always",
        "--abbrev=40",
        "--exclude=*",
        "--dirty",
    ]))
    .with_context(|| format!("no checkout of relblocks in {}", checkout.display()))?;
    // `files` passes such folders over, so the hash of the side would too.
    let hidden = text(Command::new("git").current_dir(checkout).args([
        "ls-files",
        "--",
        ":(glob)**/target/**",
    ]))?;
    ensure!(
        hidden.is_empty(),
        "the checkout tracks files in a folder named target: {hidden}"
    );
    let copy = snapshot.join("relblocks");
    fs::create_dir(&copy).with_context(|| format!("cannot create {}", copy.display()))?;
    copy_listed(checkout, &copy, &["--cached"])?;
    Ok(revision)
}

/// A manifest whose crates of relblocks come from the copy of a checkout
/// under `relblocks/`. A patch of theirs it holds already, as on a branch
/// that is built over an unreleased crate, gives way to this one.
fn patched(manifest: &str) -> Result<String> {
    let (mut kept, mut patches) = (String::new(), String::new());
    let mut in_patch = false;
    for line in manifest.lines() {
        if line.starts_with('[') {
            in_patch = line.trim_end() == "[patch.crates-io]";
            if in_patch {
                continue;
            }
        }
        let name = line.split(['=', '.']).next().unwrap_or(line).trim();
        if !in_patch {
            kept += &format!("{line}\n");
        } else if !(name.is_empty() || name.starts_with('#') || RELBLOCKS.contains(&name)) {
            patches += &format!("{line}\n");
        }
    }
    for name in RELBLOCKS {
        patches += &format!("{name} = {{ path = \"relblocks/crates/{name}\" }}\n");
    }
    // The crates inherit from the workspace of the checkout, which Cargo
    // passes over for the snapshot's own unless this one excludes it.
    let (before, after) = kept
        .trim_end()
        .split_once("[workspace]\n")
        .context("the manifest has no [workspace]")?;
    Ok(format!(
        "{before}[workspace]\nexclude = [\"relblocks\"]\n{after}\n\n[patch.crates-io]\n{patches}"
    ))
}

/// The entries of a lock, but those of the crates of relblocks.
fn locked_beside_relblocks(lock: &str) -> BTreeSet<&str> {
    lock.split("\n\n")
        .map(str::trim)
        .filter(|entry| {
            !RELBLOCKS
                .iter()
                .any(|name| entry.starts_with(&format!("[[package]]\nname = \"{name}\"\n")))
        })
        .collect()
}

/// The version of each crate of relblocks in the workspace of `directory`;
/// an error unless Cargo finds it in the copy of the checkout and nowhere
/// else. Cargo itself only warns of a patch it does not use, and prefers
/// the patches of its configuration, a parent folder's too.
fn versions_of_relblocks(directory: &Path) -> Result<Vec<String>> {
    let metadata = output(Command::new("cargo").current_dir(directory).args([
        "metadata",
        "--locked",
        "--format-version=1",
    ]))?;
    let metadata: Value = serde_json::from_slice(&metadata).context("invalid cargo metadata")?;
    let packages = metadata["packages"]
        .as_array()
        .context("cargo metadata lists no packages")?;
    // Cargo names a manifest by the directory it runs in, without symlinks.
    let crates = directory.canonicalize()?.join("relblocks/crates");
    RELBLOCKS
        .iter()
        .map(|name| {
            let manifest = crates.join(name).join("Cargo.toml");
            let mut version = None;
            for package in packages.iter().filter(|package| package["name"] == *name) {
                ensure!(
                    package["manifest_path"].as_str().map(Path::new) == Some(&manifest),
                    "{name} comes from {}, not from the checkout of relblocks: its version there \
                     may be one the workspace does not accept, or a configuration of Cargo patch it",
                    package["id"]
                );
                version = package["version"].as_str().map(str::to_owned);
            }
            version.with_context(|| format!("the workspace does not take {name}"))
        })
        .collect()
}

impl Snapshot {
    /// The two sides of a comparison, the base first: the snapshots of
    /// `revisions` in `directories`, over the two checkouts of relblocks
    /// when they are given. One revision is captured once, and so is one
    /// checkout, so that both sides hold one instant even if files change
    /// meanwhile.
    pub fn sides(
        repo: &Path,
        revisions: [&str; 2],
        directories: [PathBuf; 2],
        checkouts: Option<(&Path, &Path)>,
    ) -> Result<[Self; 2]> {
        let [before, after] = directories;
        let base = Self::capture(repo, revisions[0], before)?;
        let candidate = if revisions[0] == revisions[1] {
            base.duplicate(after)?
        } else {
            Self::capture(repo, revisions[1], after)?
        };
        let Some((before, after)) = checkouts else {
            return Ok([base, candidate]);
        };
        let one = take_checkout(before, &base.directory)?;
        let other = if before.canonicalize()? == after.canonicalize()? {
            let copy = base.directory.join("relblocks");
            copy_files(
                &copy,
                &candidate.directory.join("relblocks"),
                &files(&copy)?,
            )?;
            one.clone()
        } else {
            take_checkout(after, &candidate.directory)?
        };
        let (base, before) = base.over_relblocks(&one)?;
        let (candidate, after) = candidate.over_relblocks(&other)?;
        ensure!(
            before == after,
            "the checkouts hold different versions of {RELBLOCKS:?}: {before:?} and {after:?}; \
             a measured change raises no version"
        );
        Ok([base, candidate])
    }

    /// An error unless the directory, wherever it was moved since, takes
    /// its crates of relblocks from the checkout under it.
    pub fn check_relblocks(&self) -> Result<()> {
        versions_of_relblocks(&self.directory).map(drop)
    }

    /// The snapshot with its crates of relblocks taken from the checkout of
    /// `revision` copied under it, and their versions: a patch of the crates
    /// in the manifest, and the lock updated for them alone.
    fn over_relblocks(self, revision: &str) -> Result<(Self, Vec<String>)> {
        let manifest = self.directory.join("Cargo.toml");
        fs::write(&manifest, patched(&fs::read_to_string(&manifest)?)?)?;

        let lock = self.directory.join("Cargo.lock");
        let before = fs::read_to_string(&lock)?;
        output(
            Command::new("cargo")
                .current_dir(&self.directory)
                .arg("update")
                .args(RELBLOCKS),
        )?;
        let versions = versions_of_relblocks(&self.directory)?;
        let after = fs::read_to_string(&lock)?;
        let changed: Vec<_> = locked_beside_relblocks(&before)
            .symmetric_difference(&locked_beside_relblocks(&after))
            .filter_map(|entry| entry.lines().nth(1))
            .collect();
        ensure!(
            changed.is_empty(),
            "relblocks {revision} changes the lock beyond its own crates: {changed:?}"
        );
        let side = Self::inspect(
            self.directory,
            format!("{} over relblocks {revision}", self.revision),
        )?;
        Ok((side, versions))
    }

    fn capture(repo: &Path, revision: &str, directory: PathBuf) -> Result<Self> {
        let commit = text(Command::new("git").current_dir(repo).args([
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!(
                "{}^{{commit}}",
                if revision == "WORKTREE" {
                    "HEAD"
                } else {
                    revision
                }
            ),
        ]))?;
        fs::create_dir(&directory)?;
        if revision == "WORKTREE" {
            copy_listed(
                repo,
                &directory,
                &["--cached", "--others", "--exclude-standard"],
            )?;
        } else {
            let archive = directory.with_extension("tar");
            output(
                Command::new("git")
                    .current_dir(repo)
                    .args(["archive", "--format=tar", "--output"])
                    .arg(&archive)
                    .arg(&commit),
            )?;
            output(
                Command::new("tar")
                    .args(["-xf"])
                    .arg(&archive)
                    .arg("-C")
                    .arg(&directory),
            )?;
        }
        Self::inspect(
            directory,
            if revision == "WORKTREE" {
                format!("WORKTREE@{commit}")
            } else {
                commit
            },
        )
    }

    fn duplicate(&self, directory: PathBuf) -> Result<Self> {
        fs::create_dir(&directory)?;
        copy_files(&self.directory, &directory, &files(&self.directory)?)?;
        Self::inspect(directory, self.revision.clone())
    }

    fn inspect(directory: PathBuf, revision: String) -> Result<Self> {
        let mut hash = Sha256::new();
        let mut compatibility = BTreeMap::new();
        for path in files(&directory)? {
            let name = path.to_str().context("non-UTF-8 snapshot path")?;
            let bytes = fs::read(directory.join(&path))?;
            let file_hash = digest(&bytes);
            hash.update(name.as_bytes());
            hash.update([0]);
            hash.update(file_hash.as_bytes());
            if shapes_build(name) {
                compatibility.insert(path, file_hash);
            }
        }
        Ok(Self {
            revision,
            directory,
            compatibility,
            source_sha256: format!("{:x}", hash.finalize()),
        })
    }

    /// Refuse two sides whose builds differ, but in the files of
    /// `may_differ`: a comparison across a move between crates, or across
    /// new names, accepts that. Gives those files that do differ.
    pub fn check_compatible(
        &self,
        other: &Self,
        may_differ: &[BuildFiles],
    ) -> Result<BTreeSet<PathBuf>> {
        let (accepted, differences): (BTreeSet<_>, BTreeSet<_>) = self
            .compatibility
            .keys()
            .chain(other.compatibility.keys())
            .filter(|path| self.compatibility.get(*path) != other.compatibility.get(*path))
            .cloned()
            .partition(|path| may_differ.iter().any(|files| files.hold(path)));
        ensure!(
            differences.is_empty(),
            "incompatible benchmark/build files: {differences:?}; establish a new baseline after benchmark changes"
        );
        for required in [
            "Cargo.toml",
            "Cargo.lock",
            "crates/tessera-capi/benches/support/mod.rs",
        ] {
            ensure!(
                self.compatibility.contains_key(Path::new(required)),
                "missing {required}"
            );
        }
        for side in [self, other] {
            ensure!(
                fs::read_to_string(
                    side.directory
                        .join("crates/tessera-capi/benches/support/mod.rs")
                )?
                .contains("pub mod runner"),
                "legacy benchmarks are not supported; establish a counter baseline"
            );
        }
        Ok(accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(repo: &Path, args: &[&str]) -> Result<String> {
        text(Command::new("git").current_dir(repo).args(args))
    }

    /// Commits every file of `repo`, a repository made if it is none yet.
    fn commit(repo: &Path) -> Result<()> {
        git(repo, &["init", "-q"])?;
        git(repo, &["add", "."])?;
        git(
            repo,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
                "commit",
                "-qm",
                "fixture",
            ],
        )?;
        Ok(())
    }

    fn write(root: &Path, name: &str, text: &str) -> Result<()> {
        let path = root.join(name);
        fs::create_dir_all(path.parent().context("a file without a directory")?)?;
        Ok(fs::write(path, text)?)
    }

    #[test]
    fn the_files_that_decide_the_build_are_compared() {
        for name in [
            "Cargo.toml",
            "crates/tessera-kernels/Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            ".cargo/config.toml",
            "tools/pmu/.cargo/config",
            "relblocks/Cargo.toml",
            "relblocks/crates/relhash/Cargo.toml",
            "crates/tessera-capi/benches/support/mod.rs",
        ] {
            assert!(shapes_build(name), "{name}");
        }
        for name in [
            ".cargo/mutants.toml",
            ".cargo/mutants-avx2.toml",
            "crates/tessera-capi/.cargo/credentials.toml",
            "crates/tessera-kernels/src/table/batch.rs",
            "crates/tessera-capi/benches/README.md",
        ] {
            assert!(!shapes_build(name), "{name}");
        }
    }

    #[test]
    fn snapshots_preserve_index_dirty_files_and_untracked_sources() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let repo = temp.path().join("repo");
        fs::create_dir(&repo)?;
        for (name, value) in [
            ("Cargo.toml", "manifest"),
            ("Cargo.lock", "lock"),
            (".gitignore", "target/\n"),
            ("remove", "old"),
        ] {
            fs::write(repo.join(name), value)?;
        }
        write(
            &repo,
            "crates/tessera-capi/benches/support/mod.rs",
            "pub mod runner;",
        )?;
        commit(&repo)?;
        let clean = Snapshot::capture(&repo, "HEAD", temp.path().join("clean"))?;
        fs::write(repo.join("new.rs"), "new")?;
        fs::write(repo.join("staged.rs"), "staged")?;
        git(&repo, &["add", "staged.rs"])?;
        fs::write(repo.join("staged.rs"), "working")?;
        fs::remove_file(repo.join("remove"))?;
        fs::create_dir(repo.join("target"))?;
        fs::write(repo.join("target/ignored"), "ignored")?;
        let status = git(&repo, &["status", "--porcelain"])?;
        let index = fs::read(repo.join(".git/index"))?;
        let current = Snapshot::capture(&repo, "WORKTREE", temp.path().join("current"))?;
        assert_eq!(git(&repo, &["status", "--porcelain"])?, status);
        assert_eq!(fs::read(repo.join(".git/index"))?, index);
        assert_eq!(
            fs::read_to_string(current.directory.join("staged.rs"))?,
            "working"
        );
        assert!(current.directory.join("new.rs").exists());
        assert!(!current.directory.join("remove").exists());
        assert!(!current.directory.join("target").exists());
        clean.check_compatible(&current, &[])?;
        assert_ne!(clean.source_sha256, current.source_sha256);
        let duplicate = current.duplicate(temp.path().join("duplicate"))?;
        assert_eq!(current.source_sha256, duplicate.source_sha256);
        fs::write(repo.join("Cargo.lock"), "changed")?;
        let changed = Snapshot::capture(&repo, "WORKTREE", temp.path().join("changed"))?;
        assert!(current.check_compatible(&changed, &[]).is_err());
        current.check_compatible(&changed, &[BuildFiles::Manifests])?;
        fs::write(repo.join("rust-toolchain.toml"), "other")?;
        let other = Snapshot::capture(&repo, "WORKTREE", temp.path().join("other"))?;
        assert!(
            current
                .check_compatible(&other, &[BuildFiles::Manifests])
                .is_err()
        );
        fs::write(
            repo.join("crates/tessera-capi/benches/support/mod.rs"),
            "pub mod runner;\npub mod renamed;",
        )?;
        let named = Snapshot::capture(&repo, "WORKTREE", temp.path().join("named"))?;
        assert!(
            other
                .check_compatible(&named, &[BuildFiles::Manifests])
                .is_err()
        );
        assert_eq!(
            other.check_compatible(&named, &[BuildFiles::Benchmarks])?,
            BTreeSet::from([PathBuf::from("crates/tessera-capi/benches/support/mod.rs")])
        );
        // The benchmarks may differ, the toolchain and the lock may not.
        assert!(
            current
                .check_compatible(&named, &[BuildFiles::Benchmarks])
                .is_err()
        );
        assert!(Snapshot::capture(&repo, "HEAD", clean.directory).is_err());
        Ok(())
    }

    /// A repository that takes the crates of relblocks from crates.io, in
    /// whose place its configuration of Cargo puts the directory `vendor`,
    /// and checkouts of relblocks beside it.
    struct Fixture {
        temp: tempfile::TempDir,
        repo: PathBuf,
    }

    impl Fixture {
        fn new() -> Result<Self> {
            let temp = tempfile::tempdir()?;
            let repo = temp.path().join("repo");
            write(
                &repo,
                "Cargo.toml",
                "[workspace]\nmembers = [\"user\"]\nresolver = \"3\"\n",
            )?;
            let taken = RELBLOCKS.map(|name| format!("{name} = \"0.1.0\"\n"));
            package(&repo.join("user"), "user", "0.1.0", &taken.concat())?;
            write(
                &repo,
                ".cargo/config.toml",
                "[source.crates-io]\nreplace-with = \"vendor\"\n\
                 [source.vendor]\ndirectory = \"vendor\"\n",
            )?;
            for name in RELBLOCKS.into_iter().chain(["extra"]) {
                vendor(&repo, name, name, "0.1.0")?;
            }
            write(
                &repo,
                "crates/tessera-capi/benches/support/mod.rs",
                "pub mod runner;",
            )?;
            let fixture = Self { temp, repo };
            fixture.lock()?;
            Ok(fixture)
        }

        /// Locks the repository's workspace and commits it.
        fn lock(&self) -> Result<()> {
            output(
                Command::new("cargo")
                    .current_dir(&self.repo)
                    .arg("generate-lockfile"),
            )?;
            commit(&self.repo)
        }

        /// A checkout of relblocks whose crates have `version` and inherit
        /// their edition from its workspace.
        fn checkout(&self, name: &str, version: &str) -> Result<PathBuf> {
            let checkout = self.temp.path().join(name);
            write(
                &checkout,
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n\
                 [workspace.package]\nedition = \"2024\"\n",
            )?;
            for name in RELBLOCKS {
                let on_relhash = if name == "relhash" {
                    ""
                } else {
                    "relhash.path = \"../relhash\"\n"
                };
                package(
                    &checkout.join("crates").join(name),
                    name,
                    version,
                    on_relhash,
                )?;
            }
            write(
                &checkout,
                "crates/relhash/src/lib.rs",
                &format!("// {name}"),
            )?;
            commit(&checkout)?;
            Ok(checkout)
        }

        /// The two sides of one revision over two checkouts, in a run's
        /// directory `run`.
        fn sides(&self, run: &str, before: &Path, after: &Path) -> Result<[Snapshot; 2]> {
            let run = self.temp.path().join("runs").join(run);
            fs::create_dir_all(&run)?;
            Snapshot::sides(
                &self.repo,
                ["HEAD", "HEAD"],
                [run.join("before"), run.join("after")],
                Some((before, after)),
            )
        }

        /// The reason the sides are refused.
        fn refused(&self, before: &Path, after: &Path) -> String {
            match self.sides("refused", before, after) {
                Ok(_) => panic!("the sides are taken"),
                Err(error) => format!("{error:#}"),
            }
        }
    }

    /// Puts a crate into `directory` of `vendor`, as if it were published.
    fn vendor(repo: &Path, directory: &str, name: &str, version: &str) -> Result<()> {
        let vendored = repo.join("vendor").join(directory);
        package(&vendored, name, version, "")?;
        let checksum = digest(directory.as_bytes());
        write(
            &vendored,
            ".cargo-checksum.json",
            &format!("{{\"files\":{{}},\"package\":\"{checksum}\"}}"),
        )
    }

    fn package(directory: &Path, name: &str, version: &str, dependencies: &str) -> Result<()> {
        // A crate of a checkout alone has a workspace that gives the edition.
        let edition = if directory.parent().is_some_and(|p| p.ends_with("crates")) {
            "edition.workspace = true"
        } else {
            "edition = \"2024\""
        };
        write(
            directory,
            "Cargo.toml",
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"{version}\"\n{edition}\n\
                 [dependencies]\n{dependencies}"
            ),
        )?;
        write(directory, "src/lib.rs", "")
    }

    #[test]
    fn each_side_is_built_over_its_checkout_of_relblocks() -> Result<()> {
        let fixture = Fixture::new()?;
        let (a, b) = (
            fixture.checkout("a", "0.1.0")?,
            fixture.checkout("b", "0.1.0")?,
        );
        // Tracked files as they are, and no others.
        write(&b, "crates/relhash/src/lib.rs", "// edited")?;
        write(&b, "crates/relhash/src/untracked.rs", "")?;
        let [before, after] = fixture.sides("run", &a, &b)?;
        before.check_compatible(&after, &[])?;
        assert_ne!(before.source_sha256, after.source_sha256);
        let source = |side: &Snapshot| {
            fs::read_to_string(side.directory.join("relblocks/crates/relhash/src/lib.rs"))
        };
        assert_eq!(source(&before)?, "// a");
        assert_eq!(source(&after)?, "// edited");
        assert!(
            !after
                .directory
                .join("relblocks/crates/relhash/src/untracked.rs")
                .exists()
        );
        // Each side names its revisions.
        let head = |repo: &Path| git(repo, &["rev-parse", "HEAD"]);
        let tessera = head(&fixture.repo)?;
        assert_eq!(
            before.revision,
            format!("{tessera} over relblocks {}", head(&a)?)
        );
        assert_eq!(
            after.revision,
            format!("{tessera} over relblocks {}-dirty", head(&b)?)
        );
        // The checkouts swapped give the sides swapped.
        let [other, one] = fixture.sides("swapped", &b, &a)?;
        assert_eq!(before.source_sha256, one.source_sha256);
        assert_eq!(after.source_sha256, other.source_sha256);
        // A manifest of a checkout is compared as the side's own.
        write(&b, "crates/relkernels/Cargo.toml", &{
            let manifest = fs::read_to_string(b.join("crates/relkernels/Cargo.toml"))?;
            manifest + "[features]\nsimd = []\n"
        })?;
        let [before, after] = fixture.sides("manifests", &a, &b)?;
        let Err(error) = before.check_compatible(&after, &[]) else {
            panic!("the manifests of the checkouts differ")
        };
        assert!(
            error
                .to_string()
                .contains("{\"relblocks/crates/relkernels/Cargo.toml\"}"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn two_revisions_are_compared_over_one_checkout() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        write(&fixture.repo, "user/src/lib.rs", "// changed")?;
        let [before, after] = Snapshot::sides(
            &fixture.repo,
            ["HEAD", "WORKTREE"],
            ["before", "after"].map(|side| fixture.temp.path().join(side)),
            Some((&checkout, &checkout)),
        )?;
        before.check_compatible(&after, &[])?;
        let source = |side: &Snapshot, file: &str| fs::read_to_string(side.directory.join(file));
        assert_eq!(source(&before, "user/src/lib.rs")?, "");
        assert_eq!(source(&after, "user/src/lib.rs")?, "// changed");
        for side in [&before, &after] {
            assert_eq!(source(side, "relblocks/crates/relhash/src/lib.rs")?, "// a");
            assert!(side.revision.contains(" over relblocks "));
        }
        Ok(())
    }

    #[test]
    fn a_branch_built_over_a_checkout_gives_way_to_the_sides_own() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        let own = fixture.checkout("own", "0.1.0")?;
        let manifest = fixture.repo.join("Cargo.toml");
        let mut text = fs::read_to_string(&manifest)?;
        text += "\n[patch.crates-io]\n";
        for name in RELBLOCKS {
            let path = own.join("crates").join(name);
            text += &format!("{name} = {{ path = \"{}\" }}\n", path.display());
        }
        fs::write(&manifest, text)?;
        let [before, after] = Snapshot::sides(
            &fixture.repo,
            ["HEAD", "WORKTREE"],
            ["before", "after"].map(|side| fixture.temp.path().join(side)),
            Some((&checkout, &checkout)),
        )?;
        before.check_compatible(&after, &[])?;
        // Another patch of the branch stays, with the crates' beside it.
        let text = patched("[workspace]\n[patch.crates-io]\nserde.path = \"serde\"\n[profile]\n")?;
        assert!(text.starts_with("[workspace]\nexclude = [\"relblocks\"]\n[profile]\n"));
        assert!(text.contains("[patch.crates-io]\nserde.path = \"serde\"\nrelhash = "));
        Ok(())
    }

    #[test]
    fn a_newer_release_leaves_the_checkouts_crates_in_place() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        for name in RELBLOCKS {
            vendor(&fixture.repo, &format!("{name}-newer"), name, "0.1.1")?;
        }
        commit(&fixture.repo)?;
        let [before, after] = fixture.sides("run", &checkout, &checkout)?;
        before.check_compatible(&after, &[])?;
        Ok(())
    }

    #[test]
    fn a_kept_side_is_refused_once_a_folder_above_patches_it() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        let [side, _] = fixture.sides("run", &checkout, &checkout)?;
        side.check_relblocks()?;
        let other = fixture.checkout("other", "0.1.0")?.join("crates/relhash");
        write(
            fixture.temp.path(),
            "runs/.cargo/config.toml",
            &format!(
                "[patch.crates-io]\nrelhash.path = \"{}\"\n",
                other.display()
            ),
        )?;
        assert!(side.check_relblocks().is_err());
        Ok(())
    }

    #[test]
    fn a_crate_from_crates_io_is_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        // The workspace does not accept this relhash, which the other two
        // crates of the checkout take: one more comes from crates.io.
        let checkout = fixture.checkout("a", "0.1.0")?;
        package(&checkout.join("crates/relhash"), "relhash", "0.2.0", "")?;
        let refused = fixture.refused(&checkout, &checkout);
        assert!(
            refused.contains("relhash comes from \"registry+") && refused.contains("@0.1.0"),
            "{refused}"
        );
        Ok(())
    }

    #[test]
    fn an_unused_patch_is_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.2.0")?;
        let refused = fixture.refused(&checkout, &checkout);
        assert!(
            refused.contains("relhash comes from \"registry+"),
            "{refused}"
        );
        let lock = fixture.temp.path().join("runs/refused/before/Cargo.lock");
        assert!(fs::read_to_string(lock)?.contains("[[patch.unused]]"));
        Ok(())
    }

    #[test]
    fn a_crate_from_a_path_elsewhere_is_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        let manifest = fixture.repo.join("user/Cargo.toml");
        let text = fs::read_to_string(&manifest)?;
        let own = "relspill = { path = \"../vendor/relspill\" }";
        fs::write(&manifest, text.replace("relspill = \"0.1.0\"", own))?;
        fixture.lock()?;
        let refused = fixture.refused(&checkout, &checkout);
        assert!(
            refused.contains("relspill comes from \"path+file:")
                && refused.contains("/before/vendor/relspill"),
            "{refused}"
        );
        Ok(())
    }

    #[test]
    fn a_patch_of_a_parent_folder_is_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        let other = fixture.checkout("other", "0.1.0")?;
        // Cargo prefers it to the manifest's, on both sides alike.
        let patch = RELBLOCKS.map(|name| {
            let path = other.join("crates").join(name);
            format!("{name}.path = \"{}\"\n", path.display())
        });
        write(
            fixture.temp.path(),
            "runs/.cargo/config.toml",
            &format!("[patch.crates-io]\n{}", patch.concat()),
        )?;
        let refused = fixture.refused(&checkout, &checkout);
        assert!(
            refused.contains("relhash comes from \"path+file:")
                && refused.contains("/other/crates/relhash"),
            "{refused}"
        );
        Ok(())
    }

    #[test]
    fn two_checkouts_of_different_versions_are_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        // The workspace accepts both.
        let (a, b) = (
            fixture.checkout("a", "0.1.0")?,
            fixture.checkout("b", "0.1.1")?,
        );
        fixture.sides("newer", &b, &b)?;
        let refused = fixture.refused(&a, &b);
        assert!(refused.contains("different versions"), "{refused}");
        Ok(())
    }

    #[test]
    fn a_tracked_folder_the_hash_leaves_out_is_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        write(&checkout, "crates/relhash/src/target/avx2.rs", "")?;
        commit(&checkout)?;
        let refused = fixture.refused(&checkout, &checkout);
        assert!(refused.contains("src/target/avx2.rs"), "{refused}");
        Ok(())
    }

    #[test]
    fn a_change_of_the_lock_beyond_the_crates_is_refused() -> Result<()> {
        let fixture = Fixture::new()?;
        let checkout = fixture.checkout("a", "0.1.0")?;
        let relhash = checkout.join("crates/relhash");
        package(&relhash, "relhash", "0.1.0", "extra = \"0.1.0\"\n")?;
        let refused = fixture.refused(&checkout, &checkout);
        assert!(
            refused.contains("beyond its own crates: [\"name = \\\"extra\\\"\"]"),
            "{refused}"
        );
        Ok(())
    }
}
