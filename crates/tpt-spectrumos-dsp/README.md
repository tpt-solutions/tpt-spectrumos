# tpt-spectrumos-dsp

FFT, SIMD backend dispatch, windowing, and channel estimation for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) PHY layer.

Highlights:

- `Radix2Fft<N>` — const-generic radix-2 FFT/IFFT over power-of-two `N`,
  behind the `FftEngine<const N: usize>` trait.
- SIMD backend dispatch — a portable `ScalarBackend` plus `Avx2Backend`
  (and `Avx512Backend` behind the `avx512` feature), each gated on runtime
  CPU-feature detection via `SimdBackend::is_available()`.
- `window::apply_hann` (and Hamming) — reference-windowed sample vectors.
- `channel_estimation::least_squares_estimate` — least-squares channel
  estimation from known reference symbols.

## Unsafe policy

`dsp` is one of three crates (`dsp`, `hal`, `rt`) permitted `unsafe`, confined
to SIMD intrinsic calls inside backend implementations of `SimdBackend`. Every
`unsafe` block carries a `// SAFETY:` comment, and const generics are used to
elide bounds checks wherever possible.

## Example

```rust
use num_complex::Complex32;
use tpt_spectrumos_dsp::fft::Radix2Fft;
use tpt_spectrumos_dsp::FftEngine;

let mut buf = [Complex32::new(1.0, 0.0); 8];
Radix2Fft::<8>.forward(&mut buf);
```

## Features

- `avx512` — enable the AVX-512 (`avx512f`) FFT backend.

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
