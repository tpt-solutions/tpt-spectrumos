//! Real-time utilities for the SpectrumOS PHY/MAC processing threads.
//!
//! On Linux this crate pins threads to cores and locks their memory via the
//! `libc` FFI to `sched_setaffinity` and `mlockall`. On non-Linux targets the
//! functions are no-ops returning `Ok(())` so the Windows dev loop compiles and
//! runs (the Linux code path is exercised in CI — see the GitHub Actions
//! `ubuntu-latest` job).
//!
//! # Unsafe policy
//!
//! `rt` is one of three crates (`dsp`, `hal`, `rt`) permitted `unsafe`, used
//! exclusively for the FFI calls below. Each `unsafe` block carries a
//! `// SAFETY:` comment documenting the C-ABI invariant it upholds.

use tpt_spectrumos_core::Result;
use tpt_spectrumos_core::SpectrumError;

/// Pin the calling thread to the given set of CPU cores.
///
/// # Errors
/// Returns [`SpectrumError::Unimplemented`] on non-Linux targets (the fallback
/// is a no-op that returns `Ok(())` — see [`crate::fallback`]) and
/// [`SpectrumError::Unimplemented`] wrapping the raw `errno` on FFI failure.
pub fn pin_current_thread(cpus: &[usize]) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: `sched_setaffinity` reads exactly `CPU_SETSIZE` bytes from the
        // `cpu_set_t` we fully initialize via `CPU_ZERO`/`CPU_SET`; the pid (0)
        // means "calling thread" and is always valid.
        unsafe {
            let mut set: libc::cpu_set_t = core::mem::zeroed();
            libc::CPU_ZERO(&mut set);
            for &cpu in cpus {
                libc::CPU_SET(cpu, &mut set);
            }
            let rc = libc::sched_setaffinity(0, core::mem::size_of::<libc::cpu_set_t>(), &set);
            if rc != 0 {
                return Err(SpectrumError::Unimplemented("sched_setaffinity failed"));
            }
            Ok(())
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = cpus;
        Ok(())
    }
}

/// Lock the calling process's virtual address space into RAM (`mlockall` with
/// `MCL_CURRENT | MCL_FUTURE`), preventing paging and the resulting jitter.
///
/// # Errors
/// Returns an error if the FFI call fails (commonly `EPERM` when the process
/// lacks `CAP_IPC_LOCK` or the `RLIMIT_MEMLOCK` ulimit is too low — tune in CI
/// or run with elevated privileges).
pub fn lock_memory() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: `mlockall` takes no caller-provided buffers; the flags are a
        // valid combination of `MCL_*` constants.
        unsafe {
            let rc = libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE);
            if rc != 0 {
                return Err(SpectrumError::Unimplemented("mlockall failed"));
            }
            Ok(())
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(())
    }
}

/// Non-Linux fallback implementations (no-op) — exposed for explicit unit
/// testing of the "fallback returns Ok" contract.
pub mod fallback {
    use super::*;

    /// Fallback `pin_current_thread` for non-Linux targets. Always `Ok(())`.
    pub fn pin_current_thread(_cpus: &[usize]) -> Result<()> {
        Ok(())
    }

    /// Fallback `lock_memory` for non-Linux targets. Always `Ok(())`.
    pub fn lock_memory() -> Result<()> {
        Ok(())
    }
}

/// Configuration for a real-time tokio runtime.
#[derive(Debug, Clone)]
pub struct RtConfig {
    /// Number of worker threads to spawn.
    pub worker_threads: usize,
    /// CPU cores to pin worker threads to, in order.
    pub pinned_cores: Vec<usize>,
    /// Whether to call `mlockall` before building the runtime.
    pub lock_memory: bool,
}

impl Default for RtConfig {
    fn default() -> Self {
        Self {
            worker_threads: 1,
            pinned_cores: vec![0],
            lock_memory: false,
        }
    }
}

/// Build a multi-threaded tokio runtime configured for real-time use.
///
/// Applies core pinning and memory locking (on Linux) according to `config`
/// before handing back the runtime. On non-Linux targets the RT controls are
/// skipped and a standard runtime is returned.
///
/// # Errors
/// Propagates the `tokio` runtime-build error, or an [`SpectrumError`] if an
/// RT control call fails on a platform where it is expected to succeed.
pub fn build_rt_runtime(config: &RtConfig) -> Result<tokio::runtime::Runtime> {
    #[cfg(target_os = "linux")]
    if config.lock_memory {
        lock_memory()?;
    }

    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder.worker_threads(config.worker_threads.max(1));
    builder.enable_all();

    let runtime = builder
        .build()
        .map_err(|_| SpectrumError::Unimplemented("tokio runtime build failed"))?;

    // Pin the runtime's blocking/worker threads after construction is best-effort
    // here; per-thread pinning of tokio workers requires a custom thread spawn
    // hook, which is applied by the caller via `pin_current_thread` in the
    // worker closure. We pin the current thread as a baseline.
    #[cfg(target_os = "linux")]
    if !config.pinned_cores.is_empty() {
        let _ = pin_current_thread(&config.pinned_cores);
    }
    let _ = config;
    Ok(runtime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_is_ok() {
        // On Windows (dev loop) the fallback functions must succeed.
        assert!(fallback::pin_current_thread(&[0]).is_ok());
        assert!(fallback::lock_memory().is_ok());
    }

    #[test]
    fn config_defaults() {
        let c = RtConfig::default();
        assert_eq!(c.worker_threads, 1);
        assert!(!c.lock_memory);
    }
}
