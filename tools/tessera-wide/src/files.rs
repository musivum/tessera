//! The files of wide values: one group each, of values of three widths in
//! three forms, and one whose page of data holds the whole group.

use std::path::Path;

use anyhow::{Context, Result};
use tessera_parquet_testing::wide::{Form, Wide};

const MIB: usize = 1 << 20;

/// The distinct values of the dictionary files.
const DISTINCT: usize = 50;

/// Every file, by its name.
pub fn specs() -> Vec<(String, Wide)> {
    let mut specs = Vec::new();
    for (rows, mib) in [(1100, 1), (1100, 4), (70, 17)] {
        let width = mib * MIB;
        // Room for every distinct value and its length.
        let page_bytes = (DISTINCT + 1) * (width + 4);
        let dictionary = Form::Dictionary {
            distinct: DISTINCT,
            page_bytes,
        };
        for (name, form) in [
            ("plain", Form::Plain),
            ("delta", Form::Delta),
            ("dictionary", dictionary),
        ] {
            let wide = Wide {
                rows,
                width,
                form,
                batch: 8,
            };
            specs.push((format!("{name}-{mib}MiB"), wide));
        }
    }
    let one_page = Wide {
        rows: 1100,
        width: MIB,
        form: Form::Plain,
        batch: 1100,
    };
    specs.push(("one-page-1MiB".into(), one_page));
    specs
}

/// Writes the file at `path` unless it is there. It appears under its name
/// whole: an interrupted write leaves none.
pub fn write_missing(path: &Path, wide: &Wide) -> Result<()> {
    if !path.exists() {
        let part = path.with_extension("part");
        wide.write(&part)
            .with_context(|| format!("cannot write {}", part.display()))?;
        std::fs::rename(&part, path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The format gives a page's size in 31 bits.
    #[test]
    fn every_page_is_below_the_format_s_limit() {
        let specs = specs();
        for (name, wide) in &specs {
            assert!(wide.batch * (wide.width + 4) < 1 << 31, "{name}");
            if let Form::Dictionary { page_bytes, .. } = wide.form {
                assert!(page_bytes < 1 << 31, "{name}");
            }
        }
        let mut names: Vec<_> = specs.iter().map(|spec| &spec.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), specs.len());
    }

    #[test]
    fn a_file_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let wide = Wide {
            rows: 3,
            width: 100,
            form: Form::Plain,
            batch: 1,
        };
        let path = dir.path().join("small.parquet");
        write_missing(&path, &wide).unwrap();
        let first = std::fs::metadata(&path).unwrap().modified().unwrap();
        write_missing(&path, &wide).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), first);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
