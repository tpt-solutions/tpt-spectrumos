# tpt-spectrumos-fec

Forward error correction: LDPC and Polar encode/decode for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) PHY layer.

This crate implements one fixed, hard-coded codec of each family (5G-style but
not the full 3GPP 38.212 parameterization, which is deferred):

- `LdpcEncoder` / `LdpcDecoder` — a fixed (6,12) rate-1/2 LDPC base graph with
  systematic encoding and a damped min-sum belief-propagation decoder.
- `PolarEncoder` / `PolarDecoder` — a (16,8) Polar code with
  successive-cancellation decoding.

Both expose the `FecEncoder` / `FecDecoder` traits (encode bits → codeword;
decode soft LLRs → bits).

## Example

```rust
use tpt_spectrumos_fec::{FecEncoder, LdpcEncoder};

let enc = LdpcEncoder::new();
let info = vec![1u8, 0, 1, 1, 0, 1];
let codeword = enc.encode(&info);
```

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
