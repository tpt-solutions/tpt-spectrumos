# tpt-spectrumos (facade)

Ergonomic facade re-exporting the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) baseband
stack.

This crate re-exports every layer crate (`core`, `dsp`, `fec`, `phy`, `mac`,
`fronthaul`, `rt`, `hal`) and curates a small, deliberate `prelude` of the most
commonly needed types so applications can:

```rust
use tpt_spectrumos::prelude::*;
```

and get `IqSample`, `Radix2Fft`, the FEC codecs, `OfdmPipeline`, the MAC
scheduler/HARQ types, eCPRI/RoE, and the RT utilities in one go.

It also ships the `synthetic_loopback` example: generate synthetic bits → FEC +
QAM + OFDM modulate → frame over eCPRI → de-frame → demodulate → compare.

```sh
cargo run --example synthetic_loopback
```

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
