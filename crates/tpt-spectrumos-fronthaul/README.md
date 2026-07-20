# tpt-spectrumos-fronthaul

Fronthaul transport for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) stack:
eCPRI 1.2 common header + IQ Data, and IEEE 1914.3 Radio over Ethernet (RoE).

Both parsers are **total**: they return `Result<_, SpectrumError>` on malformed
input and never panic on truncated/garbage bytes. Round-trip
`parse(serialize(msg)) == msg` holds for every well-formed message and is
exercised by `proptest`, with a `cargo-fuzz` target under `fuzz/`.

- `ecpri` — `EcpriHeader`, `EcpriMessage`, `EcpriMessageType`
  (`parse` / `serialize`).
- `roe` — `RoeHeader`, `RoeMessage`, `RoeType` (`parse` / `serialize`).

## Example

```rust
use tpt_spectrumos_fronthaul::ecpri::{EcpriHeader, EcpriMessage, EcpriMessageType};

let msg = EcpriMessage {
    header: EcpriHeader {
        protocol_revision: 1,
        message_type: EcpriMessageType::IqData,
        payload_size: 0,
    },
    payload: vec![],
};
let bytes = msg.serialize();
let parsed = EcpriMessage::parse(&bytes).unwrap();
assert_eq!(parsed, msg);
```

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
