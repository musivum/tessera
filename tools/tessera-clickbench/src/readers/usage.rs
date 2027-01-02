//! What this process has used so far, as the system counts it. macOS keeps
//! the cycles and the instructions of each process, in the program and in
//! the kernel, and gives them without root.
#![allow(unsafe_code)]

use anyhow::Result;

/// The process's counts since its start.
#[derive(Debug, Clone, Copy)]
pub struct Usage {
    pub cycles: u64,
    pub instructions: u64,
    /// The microseconds in the kernel.
    pub kernel: u64,
    /// The bytes read from a disk, not from the system's cache of files.
    pub disk: u64,
    /// The most memory the process has held at once, in bytes.
    pub peak: u64,
}

#[cfg(target_os = "macos")]
pub fn usage() -> Result<Usage> {
    use std::mem::MaybeUninit;

    use anyhow::ensure;

    let mut info = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer is a rusage_info_v4, as RUSAGE_INFO_V4 asks, and
    // lives through the call.
    let code = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            info.as_mut_ptr().cast::<libc::rusage_info_t>(),
        )
    };
    ensure!(
        code == 0,
        "proc_pid_rusage: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: integers alone, zeroed and then filled by the system.
    let info = unsafe { info.assume_init() };
    ensure!(info.ri_cycles > 0, "the system counts no cycles here");

    let mut times = MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: the buffer is a rusage and lives through the call.
    let code = unsafe { libc::getrusage(libc::RUSAGE_SELF, times.as_mut_ptr()) };
    ensure!(code == 0, "getrusage: {}", std::io::Error::last_os_error());
    // SAFETY: integers alone, zeroed and then filled by the system.
    let kernel = unsafe { times.assume_init() }.ru_stime;
    Ok(Usage {
        cycles: info.ri_cycles,
        instructions: info.ri_instructions,
        kernel: u64::try_from(kernel.tv_sec)? * 1_000_000 + u64::try_from(kernel.tv_usec)?,
        disk: info.ri_diskio_bytesread,
        peak: info.ri_lifetime_max_phys_footprint,
    })
}

#[cfg(not(target_os = "macos"))]
pub fn usage() -> Result<Usage> {
    anyhow::bail!("the cycles of a process are counted on macOS alone")
}
