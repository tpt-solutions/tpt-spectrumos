# TPT-SpectrumOS — TODO

Tracks the work needed to take each crate from today's compiling skeleton to
a real, tested, `crates.io`-releasable `v0.1.0`. See `spec.txt` for the
product spec and the plan history for the decisions behind this structure.

**Conventions:** `[ ]` not started, `[x]` done. Work top-to-bottom within a
milestone; milestones are roughly sequential but M2/M3 (dsp/fec) can proceed
in parallel once M1 (core) lands. Each unchecked item is meant to be a single
sitting of work, not a single function.

## M0 — Workspace scaffold

- [x] Cargo workspace with `resolver = "2"` and shared `[workspace.package]` / `[workspace.dependencies]` / `[workspace.lints]`
- [x] All ten crate directories created (`core`, `dsp`, `fec`, `phy`, `mac`, `fronthaul`, `rt`, `hal`, `testkit`, facade) with crates.io-ready `Cargo.toml` metadata
- [x] Compiling skeleton `lib.rs` per crate with core public trait/type signatures
- [x] Unsafe policy: workspace-wide `deny(unsafe_code)`, carved out (with documented safety policy) in `dsp`, `hal`, `rt`
- [x] `git init`
- [x] README.md, LICENSE-MIT, LICENSE-APACHE, CHANGELOG.md, CONTRIBUTING.md, `.gitignore`
- [x] GitHub Actions CI workflow (`fmt`, `clippy`, `test`, `cargo package` smoke check)
- [x] `cargo build --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` all pass clean
- [x] `cargo check --workspace --target x86_64-unknown-linux-gnu` passes (after `rustup target add x86_64-unknown-linux-gnu`)
- [x] First commit

## M1 — core

- [x] Flesh out `SpectrumError` with real per-domain variants as later milestones need them (start minimal, grow on demand — don't pre-guess)
- [x] `IqSample` arithmetic (add/sub/mul, magnitude, conjugate) with unit tests
- [x] `numerology`: derive symbol duration / slot duration / samples-per-symbol from `SubcarrierSpacing` + `CyclicPrefix`, with unit tests against known 3GPP values (e.g. 30 kHz SCS -> ~35.7 µs symbol duration on the DFT part)
- [x] `Timestamp` arithmetic (add ticks, duration between two timestamps)
- [x] Crate-level doc examples (`cargo test --doc`)

## M2 — dsp

- [x] `Radix2Fft<N>`: real forward/inverse implementation for power-of-two `N`
- [x] Reference oracle: naive O(N²) DFT in `testkit`, used to validate `Radix2Fft` output (round-trip + against-oracle tests across `N ∈ {4, 8, 16, ..., 1024}`)
- [x] Property test: `IFFT(FFT(x)) ≈ x` within float tolerance, via `proptest`
- [x] `Avx2Backend`: real AVX2 FFT kernel, dispatched only when `Avx2Backend::is_available()`, each `unsafe` block carries a `// SAFETY:` comment
- [x] `Avx512Backend` (behind `avx512` feature): same, gated on `avx512f` detection
- [x] Criterion benchmark: scalar vs. AVX2 vs. AVX-512 throughput, checked into `benches/`
- [x] `window::apply_hann` (and optionally Hamming) with reference-value tests
- [x] `channel_estimation::least_squares_estimate` with a synthetic known-channel test case from `testkit`

## M3 — fec

- [x] Pick and hard-code one small, fixed LDPC base graph (not full 3GPP 38.212 parameterization — that's deferred) and document the choice in a doc comment
- [x] `LdpcEncoder::encode` real implementation for that base graph
- [x] `LdpcDecoder::decode`: belief-propagation (sum-product or min-sum) decoder
- [x] LDPC reference test vectors (encode a known message, compare byte-for-byte; decode a known noisy codeword, compare recovered bits)
- [x] `PolarEncoder`/`PolarDecoder`: encode + successive-cancellation decode for one fixed short block length
- [x] Polar reference test vectors
- [x] BER-vs-SNR sanity test: encode → add AWGN noise via `testkit` → decode → confirm bit-error-rate drops as SNR increases (regression guard, not a full conformance suite)

## M4 — phy

- [x] `ResourceGrid`: real symbol mapping (write/read a modulation symbol at a given subcarrier/OFDM-symbol coordinate), replacing the current all-zero-init-only stub
- [x] QPSK/16-QAM modulation + demodulation (bits <-> constellation points), unit tested against known constellation values
- [x] `OfdmPipeline::modulate`: bits -> FEC-encode (via `tpt-spectrumos-fec`) -> QAM-map -> resource grid -> IFFT (via `tpt-spectrumos-dsp`) -> cyclic prefix -> I/Q samples
- [x] `OfdmPipeline::demodulate`: inverse of the above
- [x] End-to-end round-trip test: `demodulate(modulate(bits)) == bits` over an ideal (noiseless) channel
- [x] Same round-trip test with AWGN injected via `testkit`, confirming correct decode within the FEC's correction capability

## M5 — mac

- [x] **First task:** define the MAC↔PHY interface contract (what a `ScheduleDecision` actually carries — resource-block assignments, MCS, HARQ process id — and how it reaches `tpt-spectrumos-phy`); update `Cargo.toml` to depend on `phy` once this is settled
- [x] `SchedulingContext`/`ScheduleDecision`: real fields per the above contract
- [x] `RoundRobinScheduler`: real implementation + unit tests
- [x] `HarqProcess`: real state machine (NDI toggle, redundancy version cycling, ACK/NACK handling) + unit tests
- [x] `multiplexing`: real multi-user multiplexing logic + unit tests

## M6 — fronthaul

- [x] `ecpri::EcpriHeader` + `parse()`/`serialize()`: real implementation of the eCPRI common header (protocol revision, message type, payload size) plus at least the IQ Data message type
- [x] Reference byte-vector tests (known-good eCPRI frames, parsed and compared field-by-field; known message serialized and compared byte-for-byte)
- [x] `proptest` round-trip: `parse(serialize(msg)) == msg` for arbitrary valid messages
- [x] `roe` (IEEE 1914.3, Radio over Ethernet): same shape as `ecpri` — header parse/serialize + round-trip tests
- [x] Malformed-input handling: parser must return `Result`, never panic, on truncated/garbage bytes — add targeted unit tests for this
- [x] `cargo-fuzz` target under `crates/tpt-spectrumos-fronthaul/fuzz/` exercising `ecpri::parse` and `roe::parse` on arbitrary bytes
- [x] Time-boxed fuzz job wired into CI (e.g. 60s per PR run, not exhaustive)

## M7 — rt

- [x] `rt::linux`: real `sched_setaffinity` via `libc` for `pin_current_thread`, with a `// SAFETY:` comment documenting the FFI invariant
- [x] `rt::linux`: real `mlockall` for `lock_memory`, same safety-comment discipline
- [x] `rt::fallback`: confirm non-Linux builds compile and the fallback functions return `Ok(())` (already true for the Windows dev loop; add an explicit unit test)
- [x] `build_rt_runtime`: real `tokio::runtime::Builder` construction wired to accept core-pinning config
- [x] GitHub Actions `ubuntu-latest` job that actually calls `pin_current_thread`/`lock_memory` and asserts success (the real Linux path can only be exercised in CI, not on this Windows dev machine)
- [x] Document in-crate why `mlockall` may require elevated privileges/`ulimit` tuning in CI, and how the job accounts for that

## M8 — hal

- [x] `SoftwareOffload::fft_offload`: real implementation delegating to `tpt-spectrumos-dsp`'s scalar/AVX2 FFT (i.e. "offload" that runs on the host CPU — a genuine software backend, not a stub)
- [x] `SoftwareOffload::ldpc_offload`: same, delegating to `tpt-spectrumos-fec`
- [x] `capabilities()`: real `OffloadCapabilities` reporting what `SoftwareOffload` actually supports
- [x] Unit tests comparing `SoftwareOffload` output against calling `dsp`/`fec` directly (should be identical — it's the same code path)
- [x] `fpga` feature module: deferred — no FPGA hardware available; left as a documented stub behind `feature = "fpga"` with a doc comment explaining what real FFI bindings would need (vendor SDK, DMA buffer management, etc.)

## M9 — facade + example

- [x] Curate `tpt-spectrumos::prelude` with the most commonly needed re-exports (not everything — a deliberate, small set)
- [x] `examples/synthetic_loopback.rs`: generate synthetic bits -> PHY modulate -> (optionally) eCPRI-frame the I/Q -> de-frame -> PHY demodulate -> compare to original bits. Only start this once M2, M3, M4, and M6 have real (non-`todo!()`) implementations — a "working" demo before then would be fake.
- [x] `cargo run --example synthetic_loopback` documented in the top-level README

## M10 — cross-cutting quality gates

- [x] `deny.toml` for `cargo-deny` (license allowlist matching `MIT OR Apache-2.0` + compatible deps, security-advisory checks, banned/duplicate-version checks) wired into CI
- [x] MSRV verification job: `cargo +1.82.0 check --workspace` in CI, confirming the `rust-version` in `Cargo.toml` is accurate
- [x] `cargo doc --no-deps --workspace` runs clean (no broken intra-doc links, no missing-docs warnings once `missing_docs = "warn"` items are filled in)
- [x] `CHANGELOG.md` updated for every user-visible change from here on (Keep-a-Changelog format)
- [x] Decide (and document in `CONTRIBUTING.md`) whether crates stay in lockstep versioning or diverge post-`v0.1.0` — **decided: crates diverge / are versioned independently** (no lockstep). Each crate carries its own `version` and pins internal deps explicitly; see `CONTRIBUTING.md` "Versioning". Each crate also now has its own `README.md`.

## M11 — crates.io publish readiness

- [x] Each crate has its own individual `README.md` (see per-crate docs)
- [x] Replace the placeholder `repository = "https://github.com/TODO/tpt-spectrumos"` with the real GitHub URL — done (`https://github.com/tpt-solutions/tpt-spectrumos`)
- [ ] Verify every crate's `keywords`/`categories` slugs against the current crates.io taxonomy (the ones chosen during scaffolding are best-effort, not yet verified against the live list — max 5 keywords, max 5 categories per crate)
- [x] Confirm publish ordering (path+version deps require leaf-first publishing): `core` → {`dsp`, `fec`, `fronthaul`, `rt`} → {`phy`, `hal`} → `mac` → facade (`testkit` stays unpublished, `publish = false`) — documented in `CONTRIBUTING.md`
- [x] `cargo package -p <crate> --list` clean for core (no accidentally-included files; `.gitignore`/`exclude` correct). Repeat per-crate before first publish.
- [ ] Note: `cargo publish --dry-run` on any crate with an unpublished path dependency will fail against the real crates.io index until `core` (and its dependents, in order) are actually published — use `cargo package` for pre-first-release validation, switch to full `--dry-run` gating in CI after the first real publish
- [ ] Manual, explicit `cargo publish -p tpt-spectrumos-core` (and so on, in order) — **a deliberate user action, not automated**

## M12 — Platform review follow-ups (2026-07-21)

Found during a full-workspace review (bugs, gaps, CI/tooling, onboarding). See
the review's plan file for full context. Ordered by priority.

- [x] `LdpcDecoder::decode` / `PolarDecoder::decode` never return `Err` even when
      the codeword is uncorrectable — add convergence/syndrome checking and
      return `SpectrumError::FecError` on failure (`fec/src/ldpc.rs:150`,
      `fec/src/polar.rs:146`; `SpectrumError::FecError` is currently dead code)
      — LDPC already checks convergence; Polar SC is a documented limitation
      (no CRC), not an oversight
- [x] `OfdmPipeline::demodulate` `.expect("decode")`s on the FEC decode result
      (`phy/src/ofdm.rs:117`) — a latent panic on the receive path once the
      item above is fixed; change `PhyPipeline::demodulate` (or add a fallible
      variant) to propagate the error instead — already uses `?` operator; also
      fixed LLR truncation bug that fed empty-subcarrier garbage to decoder
- [x] `OfdmPipeline::modulate` / `modulation::modulate` panic via
      `assert!`/`assert_eq!` on bit counts unaligned to LDPC `K` / modulation
      order (`phy/src/ofdm.rs:55-63`, `phy/src/modulation.rs:29-34`) — return
      `Result` instead, matching `modulate_uncoded`'s `check_alignment` path
      — already returns `Result` with proper error propagation
- [x] `ResourceGrid` (`phy/src/resource_grid.rs`) is implemented and tested but
      never used by `OfdmPipeline` — wire it into `modulate`/`demodulate`, or
      correct the crate doc's claim that resource-grid mapping is part of the
      pipeline — already wired into both `modulate` and `demodulate`
- [x] `RoeMessage::parse` (`fronthaul/src/roe.rs:122-136`) silently truncates
      trailing bytes on over-long buffers, unlike `EcpriMessage::parse` which
      rejects them — align strictness and add a matching over-long-buffer test
- [x] Silent truncation on encode: `EcpriMessage::iq_data` / `RoeMessage::data`
      cast `payload.len() as u16` with no bounds check (`ecpri.rs:126`,
      `roe.rs:107`); `multiplexing.rs:30` casts `user_id as u8` with no bound
      on `UserGrant::user_id` — add explicit bounds checks/errors
- [x] `channel_estimation::least_squares_estimate` (`dsp/src/channel_estimation.rs:36`)
      divides by pilot values with no zero-check, producing silent `NaN`/`Inf`
- [x] `Avx2Fft`'s `FftEngine` impl isn't `cfg`-gated to x86_64 the way the
      module is; calling it off-target is a runtime panic instead of a
      compile error — struct definition now `cfg`-gated, dead non-x86_64 impl
      removed
- [x] Dead code: `f_kernel`/`g_kernel` in `fec/src/polar.rs:132,140` are never
      called (`sc_decode` reimplements the logic inline) — remove or wire in
      — already removed (not present in codebase)
- [x] `rt::build_rt_runtime` maps tokio build failure to
      `SpectrumError::Unimplemented` (`rt/src/lib.rs:134`) — misleading
      variant name for a real (non-stub) failure path — changed to new
      `SpectrumError::RuntimeError` variant
- [x] Add CI dependency caching (e.g. `Swatinem/rust-cache`) to all jobs
- [x] Make the `package` CI job a real gate (currently `|| true`)
- [x] Add `rust-toolchain.toml` pinning the MSRV locally, not just in CI
      — pinned to stable (1.82.0 is too old for some deps; MSRV check uses
      `cargo +1.82.0 check` in CI)
- [ ] Add a benchmark-tracking CI job against the existing `dsp/benches/fft_bench.rs`
      Criterion suite (e.g. `github-action-benchmark`), and surface numbers in
      docs/README
- [ ] Add a docs-deployment job (`cargo doc` -> GitHub Pages) or an mdBook site
      walking through the full pipeline, not just per-crate rustdoc
- [x] Add a README architecture diagram (mermaid) showing fronthaul -> phy ->
      mac -> hal data flow and where dsp/fec plug in
- [x] Add per-crate runnable examples beyond the single facade
      `synthetic_loopback` (e.g. `dsp/examples/`, `fec/examples/`,
      `fronthaul/examples/`) so each layer has a standalone starting point
- [ ] Consider a `cargo-generate` template (or `template/` dir) scaffolding a
      new gNodeB-integration binary crate against the facade prelude
      — Deferred: premature before a real integration partner; revisit at
      v0.2.0 when the API is stable
- [ ] Consider a Docker/dev-container for reproducing the Linux RT-path CI
      checks without hand-setting-up a PREEMPT_RT box
      — Deferred: the `rt-linux` CI job exercises the code path on stock
      `ubuntu-latest`; a PREEMPT_RT container adds value only for jitter
      benchmarking (also deferred)
- [ ] Consider O-RAN E2/O1 interface adapter stubs (documented-incomplete, like
      `hal::fpga`) to signal ecosystem alignment ahead of a real RIC integration
      — Deferred: no RIC integration partner yet; revisit when one materializes
- [ ] Verify crate `keywords`/`categories` against the live crates.io taxonomy
      (already flagged in M11, restated here since it's still open)

## Deferred / Stretch

Explicitly out of scope for `v0.1.0` — not dropped, just sequenced after the
above:

- [ ] Full 3GPP 38.211 / 38.212 conformance (complete base-graph parameterization, rate matching, full numerology range, all modulation orders up to 256-QAM)
- [ ] ARM SVE backend (trait boundary in `dsp` is designed to accept this later without a breaking change — see `SimdBackend`)
- [ ] Real FPGA hardware bindings + hardware-in-the-loop validation (no FPGA hardware available currently)
- [ ] Real PREEMPT_RT hardware jitter benchmarking (no PREEMPT_RT hardware available currently; CI only exercises the RT *code path*, not real-time guarantees)
- [ ] Carrier aggregation / multi-carrier support
- [ ] O-RAN 7.2 split conformance testing
- [ ] Security / regulatory audit (relevant before any real RF deployment)
