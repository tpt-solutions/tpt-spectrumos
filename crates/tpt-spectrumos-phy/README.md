# tpt-spectrumos-phy

OFDM modulation/demodulation and resource-grid mapping for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) PHY layer.

This crate wires together [`tpt-spectrumos-dsp`](../tpt-spectrumos-dsp) and
[`tpt-spectrumos-fec`](../tpt-spectrumos-fec) into a complete baseband pipeline:

- `modulation` — QPSK / 16-QAM map and soft-LLR demodulation.
- `resource_grid` — write/read modulation symbols at a subcarrier / OFDM-symbol
  coordinate.
- `ofdm` — `OfdmPipeline` implementing the `PhyPipeline` trait:
  `modulate` (bits → FEC → QAM → resource grid → IFFT → cyclic prefix → I/Q)
  and the inverse `demodulate`.

## Example

```rust
use tpt_spectrumos_core::IqSample;
use tpt_spectrumos_phy::ofdm::OfdmPipeline;
use tpt_spectrumos_phy::PhyPipeline;

let pipeline = OfdmPipeline::new();
let bits = vec![1u8, 0, 1, 1, 0, 0, 1, 0];
let iq: Vec<IqSample> = pipeline.modulate(&bits);
let recovered = pipeline.demodulate(&iq);
```

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
