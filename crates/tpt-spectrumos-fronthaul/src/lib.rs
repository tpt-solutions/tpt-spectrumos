//! Fronthaul transport: eCPRI 1.2 common header + IQ Data message, and
//! IEEE 1914.3 Radio over Ethernet (RoE).
//!
//! Both parsers are total: they return `Result<_, SpectrumError>` on malformed
//! input and never panic on truncated/garbage bytes. Round-trip
//! `parse(serialize(msg)) == msg` holds for every well-formed message, and is
//! exercised by `proptest`.

pub mod ecpri;
pub mod roe;

pub use ecpri::{EcpriHeader, EcpriMessage, EcpriMessageType};
pub use roe::{RoeHeader, RoeMessage, RoeType};
