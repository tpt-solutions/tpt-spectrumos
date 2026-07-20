# tpt-spectrumos-core

Shared foundational types for the [TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos)
Rust 5G/6G OpenRAN baseband stack.

This crate has no DSP logic of its own — it defines the vocabulary that every
other `tpt-spectrumos-*` crate builds on:

- `IqSample` — a single complex baseband I/Q sample with arithmetic
  (`Add`/`Sub`/`Mul`), `magnitude`, `conjugate`, and `scale`.
- `SpectrumError` — the shared error taxonomy across the stack.
- `numerology` — derive symbol/slot durations and samples-per-symbol from
  `SubcarrierSpacing` + `CyclicPrefix`.
- `Timestamp` — a monotonic sample-clock tick with `add_ticks` /
  `duration_since` arithmetic.

## Example

```rust
use tpt_spectrumos_core::IqSample;

let a = IqSample::new(1.0, 2.0);
let b = IqSample::new(3.0, -1.0);
let sum = a + b;
assert_eq!(sum, IqSample::new(4.0, 1.0));
```

## Versioning

This crate is versioned independently of the rest of the workspace (see the
[`Versioning`](../../CONTRIBUTING.md#versioning) section of `CONTRIBUTING.md`).
Its internal and external dependency requirements are pinned explicitly in this
crate's `Cargo.toml`.

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
