# Changelog

All notable user-visible changes to the TPT-SpectrumOS crates are documented in
this file. The format is based on [Keep a Changelog](https://keepachangelog.com/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0] - Unreleased

### Added
- `tpt-spectrumos-core`: `IqSample` arithmetic, `SpectrumError` taxonomy,
  5G numerology helpers, and monotonic `Timestamp`.
- `tpt-spectrumos-dsp`: const-generic radix-2 FFT (`Radix2Fft`) with a naive
  DFT oracle, AVX2 (and AVX-512 behind `avx512`) SIMD backends, Hann/Hamming
  windows, and least-squares channel estimation.
- `tpt-spectrumos-fec`: fixed (6,12) rate-1/2 LDPC codec (systematic encode +
  damped min-sum belief propagation) and a (16,8) Polar codec (successive
  cancellation).
- `tpt-spectrumos-phy`: QPSK/16-QAM modulation with soft LLR demodulation,
  an OFDM modulate/demodulate pipeline (FEC → QAM → IFFT → cyclic prefix), and
  a resource grid.
- `tpt-spectrumos-mac`: round-robin scheduler, HARQ process state machine, and
  multi-user multiplexing.
- `tpt-spectrumos-fronthaul`: eCPRI 1.2 common header + IQ Data and IEEE 1914.3
  (RoE) parse/serialize with round-trip and malformed-input tests, plus a
  `cargo-fuzz` target.
- `tpt-spectrumos-rt`: Linux `sched_setaffinity`/`mlockall` real-time
  utilities with a safe fallback, and a tokio runtime builder.
- `tpt-spectrumos-hal`: software FEC/FFT offload backend.
- `tpt-spectrumos` (facade): curated `prelude` and the `synthetic_loopback`
  example.
- `tpt-spectrumos-testkit`: naive DFT/IDFT oracle, AWGN injection, and known
  channel fixtures (internal, `publish = false`).

### Changed
- **Per-crate versioning.** The workspace no longer uses lockstep
  `version.workspace = true`. Each crate carries its own `version` and pins its
  internal path dependencies with an explicit `version = "..."` in its local
  `Cargo.toml`; the shared `[workspace.package]` no longer holds a `version`.
  See the "Versioning" section of `CONTRIBUTING.md`.
- Added an individual `README.md` to each published crate documenting its
  responsibility, public API, and usage example.
