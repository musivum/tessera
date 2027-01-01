//! The peak memory of a live process, as the operating system keeps it: on
//! macOS the lifetime peak of its physical footprint, on Linux its peak
//! resident set, `VmHWM`. The two count different pages, so readings
//! compare on one system only.

use std::process::Command;

use anyhow::{Context, Result};

/// The peak of the process `pid`, in bytes.
pub fn peak(pid: u32) -> Result<u64> {
    let (text, bytes) = if cfg!(target_os = "macos") {
        let output = Command::new("/usr/bin/footprint")
            .args(["-f", "bytes", "-p", &pid.to_string()])
            .output()
            .context("cannot run footprint")?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let bytes = of_footprint(&text);
        (text, bytes)
    } else {
        let text = std::fs::read_to_string(format!("/proc/{pid}/status"))
            .with_context(|| format!("cannot read the status of process {pid}"))?;
        let bytes = of_status(&text);
        (text, bytes)
    };
    bytes.with_context(|| format!("no peak of process {pid} in:\n{text}"))
}

/// The number after `key` at the start of a line.
fn number_after(text: &str, key: &str) -> Option<u64> {
    let line = text.lines().find_map(|line| line.trim().strip_prefix(key));
    line?.split_whitespace().next()?.parse().ok()
}

/// The peak in the output of macOS's `footprint -f bytes`.
fn of_footprint(text: &str) -> Option<u64> {
    number_after(text, "phys_footprint_peak:")
}

/// The peak in Linux's `/proc/<pid>/status`, which gives kilobytes.
fn of_status(text: &str) -> Option<u64> {
    number_after(text, "VmHWM:").map(|kilobytes| kilobytes * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readings_of_both_systems() {
        let footprint = "zsh [7]: 64-bit    Footprint: 2310504 B (16384 bytes per page)\n\
                         Auxiliary data:\n    phys_footprint: 2310504 B\n    \
                         phys_footprint_peak: 2982248 B\n";
        assert_eq!(of_footprint(footprint), Some(2_982_248));
        let status = "Name:\tpostgres\nVmPeak:\t  201000 kB\nVmHWM:\t   10240 kB\n";
        assert_eq!(of_status(status), Some(10_240 * 1024));
        assert_eq!(of_status(footprint), None);
    }

    /// A process that held 64 MiB once reads so after it gave them back.
    #[test]
    fn the_peak_outlives_the_memory() {
        let held = vec![1u8; 64 << 20];
        std::hint::black_box(&held);
        drop(held);
        assert!(peak(std::process::id()).unwrap() >= 64 << 20);
    }
}
