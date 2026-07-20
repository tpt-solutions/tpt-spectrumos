# tpt-spectrumos-rt

Real-time utilities for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) PHY/MAC
processing threads.

- `pin_current_thread` — pin the calling thread to a set of CPU cores via the
  Linux `libc` `sched_setaffinity` FFI.
- `lock_memory` — lock the process address space into RAM via `mlockall`
  (`MCL_CURRENT | MCL_FUTURE`) to avoid paging jitter.
- `fallback` — no-op implementations that return `Ok(())` on non-Linux targets
  (so the Windows dev loop compiles and runs; the real Linux path is exercised
  in CI).
- `build_rt_runtime` — construct a multi-threaded tokio runtime with
  core-pinning / memory-locking configured via `RtConfig`.

## Unsafe policy

`rt` is one of three crates (`dsp`, `hal`, `rt`) permitted `unsafe`, used
exclusively for the FFI calls above. Each `unsafe` block carries a `// SAFETY:`
comment documenting the C-ABI invariant it upholds.

> `mlockall` may require `CAP_IPC_LOCK` or a raised `RLIMIT_MEMLOCK` ulimit in
> CI; the GitHub Actions `ubuntu-latest` job accounts for this. See the in-crate
> docs for details.

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
