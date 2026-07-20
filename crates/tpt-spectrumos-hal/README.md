# tpt-spectrumos-hal

Hardware abstraction / offload backend for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) stack.

- `SoftwareOffload` — a genuine software offload backend that runs the FFT and
  LDPC kernels on the host CPU by delegating to [`tpt-spectrumos-dsp`] and
  [`tpt-spectrumos-fec`], wrapped behind a uniform offload interface
  (`fft_offload`, `ifft_offload`, `ldpc_offload_encode`/`_decode`).
- `OffloadCapabilities` — reports what a backend accelerates (`fft`, `ldpc`,
  `hardware`).

The `fpga` feature module is a **documented stub**: real FPGA offload would
require vendor SDK FFI and DMA buffer management that is out of scope for
`v0.1.0` (no hardware available).

## Unsafe policy

`hal` is one of three crates (`dsp`, `hal`, `rt`) permitted `unsafe`, confined
to delegating into the SIMD paths of `dsp`. Each `unsafe` block carries a
`// SAFETY:` comment.

## Example

```rust
use tpt_spectrumos_hal::SoftwareOffload;

let hal = SoftwareOffload::new();
assert!(hal.capabilities().fft && hal.capabilities().ldpc);
```

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
