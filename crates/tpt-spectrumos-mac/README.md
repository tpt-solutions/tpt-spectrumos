# tpt-spectrumos-mac

MAC layer scheduling, HARQ, and multiplexing for the
[TPT-SpectrumOS](https://github.com/tpt-solutions/tpt-spectrumos) gNodeB stack.

This crate defines the MAC↔PHY interface contract and its real implementations:

- `SchedulingContext` / `ScheduleDecision` / `UserGrant` — the scheduling
  contract: per-user resource-block assignments, chosen `Mcs`, and HARQ process
  id. `ScheduleDecision` is consumed by the PHY pipeline to place each user's
  coded bits into the resource grid.
- `RoundRobinScheduler` — a `Scheduler` implementation that rotates grants
  across active users.
- `HarqProcess` — a HARQ state machine (NDI toggle, redundancy-version
  cycling, ACK/NACK handling).
- `multiplexing` — multi-user resource-block multiplexing logic.

## Example

```rust
use tpt_spectrumos_mac::{RoundRobinScheduler, Scheduler, SchedulingContext};

let mut sched = RoundRobinScheduler::new();
let ctx = SchedulingContext {
    num_users: 2,
    total_resource_blocks: 10,
    pending_bits: vec![100, 100],
};
let decision = sched.schedule(&ctx);
assert_eq!(decision.grants.len(), 2);
```

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.
