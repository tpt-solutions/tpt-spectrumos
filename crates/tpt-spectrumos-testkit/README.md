# tpt-spectrumos-testkit

Shared test oracles, AWGN noise, and reference vectors for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) stack.

This crate is **internal and unpublished** (`publish = false`). It provides:

- `naive_dft` / `naive_idft` — O(N²) reference DFT/IDFT oracles used to validate
  the radix-2 FFT implementations in `tpt-spectrumos-dsp`.
- `XorShift` — a small deterministic RNG (no external crates) for reproducible
  AWGN.
- `KnownChannel` — a synthetic complex-gain + optional AWGN channel fixture
  used by the `dsp` / `fec` / `phy` validation suites.

It is intended for use as a `[dev-dependencies]` only and is not part of the
published workspace.

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
