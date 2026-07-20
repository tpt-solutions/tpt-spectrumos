//! PHY pipeline: OFDM modulation/demodulation and resource-grid mapping,
//! wiring together [`tpt_spectrumos_dsp`] and [`tpt_spectrumos_fec`].

// Subcarrier/array access loops are intentionally indexed by position.
#![allow(clippy::needless_range_loop)]

pub mod modulation;
pub mod ofdm;
pub mod resource_grid;

use tpt_spectrumos_core::IqSample;

/// A modulate/demodulate pipeline from bits to I/Q samples and back.
pub trait PhyPipeline {
    /// Modulate a bitstream into transmit I/Q samples.
    fn modulate(&self, bits: &[u8]) -> Vec<IqSample>;
    /// Demodulate received I/Q samples back into a bitstream.
    fn demodulate(&self, samples: &[IqSample]) -> Vec<u8>;
}
