//! Ergonomic facade re-exporting the TPT-SpectrumOS baseband stack.
//!
//! The [`prelude`] gathers the most commonly used types across the stack so
//! applications can `use tpt_spectrumos::prelude::*;` and get started quickly.

pub use tpt_spectrumos_core as core;
pub use tpt_spectrumos_dsp as dsp;
pub use tpt_spectrumos_fec as fec;
pub use tpt_spectrumos_fronthaul as fronthaul;
pub use tpt_spectrumos_hal as hal;
pub use tpt_spectrumos_mac as mac;
pub use tpt_spectrumos_phy as phy;
pub use tpt_spectrumos_rt as rt;

/// A small, deliberate set of the most commonly needed re-exports.
pub mod prelude {
    pub use tpt_spectrumos_core::numerology::{CyclicPrefix, SlotConfig, SubcarrierSpacing};
    pub use tpt_spectrumos_core::{IqSample, SpectrumError, Timestamp};
    pub use tpt_spectrumos_dsp::fft::Radix2Fft;
    pub use tpt_spectrumos_dsp::FftEngine;
    pub use tpt_spectrumos_fec::{
        FecDecoder, FecEncoder, LdpcDecoder, LdpcEncoder, PolarDecoder, PolarEncoder,
    };
    pub use tpt_spectrumos_fronthaul::{ecpri, roe};
    pub use tpt_spectrumos_hal::{OffloadCapabilities, SoftwareOffload};
    pub use tpt_spectrumos_mac::{
        HarqProcess, RoundRobinScheduler, ScheduleDecision, Scheduler, SchedulingContext,
    };
    pub use tpt_spectrumos_phy::modulation::{demodulate, modulate, Modulation};
    pub use tpt_spectrumos_phy::ofdm::OfdmPipeline;
    pub use tpt_spectrumos_phy::resource_grid::ResourceGrid;
    pub use tpt_spectrumos_phy::PhyPipeline;
    pub use tpt_spectrumos_rt::{build_rt_runtime, lock_memory, pin_current_thread, RtConfig};
}
