//! 3GPP-style numerology types (subcarrier spacing, cyclic prefix, slot
//! configuration) plus the timing math derived from them.
//!
//! # Examples
//!
//! ```
//! use tpt_spectrumos_core::numerology::{SubcarrierSpacing, CyclicPrefix};
//!
//! // 30 kHz SCS, normal cyclic prefix.
//! let cfg = SubcarrierSpacing::Khz30.slot_config(CyclicPrefix::Normal);
//! // The DFT (useful) part of a symbol is ~33.3 us at 30 kHz SCS.
//! let useful_us = cfg.useful_symbol_duration() * 1e6;
//! assert!((useful_us - 33.3).abs() < 0.5);
//! ```

use crate::{Result, SpectrumError};

/// Subcarrier spacing, per 3GPP numerology `mu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubcarrierSpacing {
    /// 15 kHz (mu = 0).
    Khz15,
    /// 30 kHz (mu = 1).
    Khz30,
    /// 60 kHz (mu = 2).
    Khz60,
    /// 120 kHz (mu = 3).
    Khz120,
}

impl SubcarrierSpacing {
    /// The numerology index `mu` (0..=3).
    pub fn mu(&self) -> u8 {
        match self {
            SubcarrierSpacing::Khz15 => 0,
            SubcarrierSpacing::Khz30 => 1,
            SubcarrierSpacing::Khz60 => 2,
            SubcarrierSpacing::Khz120 => 3,
        }
    }

    /// Subcarrier spacing in Hz.
    pub fn hz(&self) -> u32 {
        match self {
            SubcarrierSpacing::Khz15 => 15_000,
            SubcarrierSpacing::Khz30 => 30_000,
            SubcarrierSpacing::Khz60 => 60_000,
            SubcarrierSpacing::Khz120 => 120_000,
        }
    }

    /// Number of slots per radio frame (10 ms) for this numerology.
    ///
    /// 3GPP: slots per frame = `2^mu`.
    pub fn slots_per_frame(&self) -> u32 {
        1u32 << self.mu()
    }

    /// Number of OFDM symbols per slot (depends on cyclic prefix and SCS).
    ///
    /// - Normal CP: 14 symbols.
    /// - Extended CP: 12 symbols (only valid at 60 kHz SCS).
    pub fn symbols_per_slot(&self, cp: CyclicPrefix) -> Result<u32> {
        match (self, cp) {
            (SubcarrierSpacing::Khz60, CyclicPrefix::Extended) => Ok(12),
            (_, CyclicPrefix::Normal) => Ok(14),
            _ => Err(SpectrumError::InvalidNumerology(
                "extended cyclic prefix is only valid at 60 kHz SCS",
            )),
        }
    }

    /// Build a [`SlotConfig`] for this SCS with the given cyclic prefix.
    pub fn slot_config(&self, cyclic_prefix: CyclicPrefix) -> SlotConfig {
        SlotConfig {
            scs: *self,
            cyclic_prefix,
        }
    }
}

/// Cyclic prefix length variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CyclicPrefix {
    /// Normal cyclic prefix.
    Normal,
    /// Extended cyclic prefix (only valid at 60 kHz SCS).
    Extended,
}

/// A slot's timing configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotConfig {
    /// Subcarrier spacing for this slot.
    pub scs: SubcarrierSpacing,
    /// Cyclic prefix variant for this slot.
    pub cyclic_prefix: CyclicPrefix,
}

impl SlotConfig {
    /// Duration in seconds of the useful (DFT) part of one OFDM symbol.
    ///
    /// `T_u = 1 / (subcarrier spacing)`.
    pub fn useful_symbol_duration(&self) -> f64 {
        1.0 / (self.scs.hz() as f64)
    }

    /// Duration in seconds of the cyclic prefix for the `symbol_index`-th
    /// symbol in a slot.
    ///
    /// Per 3GPP TS 38.211, the first (and, for normal CP, the symbol at index
    /// 7) have a slightly longer CP than the rest. Values used here are the
    /// well-known normal/extended CP durations in microseconds.
    pub fn cyclic_prefix_duration(&self, symbol_index: u32) -> f64 {
        let cp_us = match (self.scs, self.cyclic_prefix, symbol_index) {
            // Normal CP: longer CP on first and 7th symbol.
            (SubcarrierSpacing::Khz15, CyclicPrefix::Normal, 0 | 7) => 5.2083,
            (SubcarrierSpacing::Khz15, CyclicPrefix::Normal, _) => 4.6875,
            (SubcarrierSpacing::Khz30, CyclicPrefix::Normal, 0 | 7) => 2.6042,
            (SubcarrierSpacing::Khz30, CyclicPrefix::Normal, _) => 2.3438,
            (SubcarrierSpacing::Khz60, CyclicPrefix::Normal, 0 | 7) => 1.3021,
            (SubcarrierSpacing::Khz60, CyclicPrefix::Normal, _) => 1.1719,
            (SubcarrierSpacing::Khz120, CyclicPrefix::Normal, 0 | 7) => 0.6510,
            (SubcarrierSpacing::Khz120, CyclicPrefix::Normal, _) => 0.5859,
            // Extended CP (60 kHz only): uniform.
            (SubcarrierSpacing::Khz60, CyclicPrefix::Extended, _) => 4.1667,
            _ => 0.0,
        };
        cp_us * 1e-6
    }

    /// Total duration in seconds of one OFDM symbol (useful part + CP).
    pub fn symbol_duration(&self, symbol_index: u32) -> f64 {
        self.useful_symbol_duration() + self.cyclic_prefix_duration(symbol_index)
    }

    /// Total duration in seconds of one slot (all symbols summed).
    pub fn slot_duration(&self) -> Result<f64> {
        let n = self.scs.symbols_per_slot(self.cyclic_prefix)?;
        let mut total = 0.0;
        for s in 0..n {
            total += self.symbol_duration(s);
        }
        Ok(total)
    }

    /// Duration in Hz-free form: number of samples (at the given sampling
    /// rate) per useful symbol. Useful for sizing FFT buffers.
    pub fn samples_per_symbol(&self, sample_rate_hz: f64) -> u64 {
        (self.useful_symbol_duration() * sample_rate_hz).round() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn useful_symbol_30khz_about_33_3us() {
        let cfg = SubcarrierSpacing::Khz30.slot_config(CyclicPrefix::Normal);
        let useful = cfg.useful_symbol_duration() * 1e6;
        assert!((useful - 33.33).abs() < 0.5, "got {useful} us");
    }

    #[test]
    fn useful_symbol_15khz_about_66_7us() {
        let cfg = SubcarrierSpacing::Khz15.slot_config(CyclicPrefix::Normal);
        let useful = cfg.useful_symbol_duration() * 1e6;
        assert!((useful - 66.67).abs() < 0.5, "got {useful} us");
    }

    #[test]
    fn slot_duration_30khz_normal_about_0_5ms() {
        let cfg = SubcarrierSpacing::Khz30.slot_config(CyclicPrefix::Normal);
        let slot = cfg.slot_duration().unwrap() * 1e3;
        // 14 symbols; slot duration at 30 kHz normal CP ≈ 0.5 ms.
        assert!((slot - 0.5).abs() < 0.02, "got {slot} ms");
    }

    #[test]
    fn symbols_per_slot_counts() {
        assert_eq!(
            SubcarrierSpacing::Khz15
                .symbols_per_slot(CyclicPrefix::Normal)
                .unwrap(),
            14
        );
        assert_eq!(
            SubcarrierSpacing::Khz60
                .symbols_per_slot(CyclicPrefix::Extended)
                .unwrap(),
            12
        );
        assert!(SubcarrierSpacing::Khz15
            .symbols_per_slot(CyclicPrefix::Extended)
            .is_err());
    }

    #[test]
    fn samples_per_symbol_normalized() {
        let cfg = SubcarrierSpacing::Khz30.slot_config(CyclicPrefix::Normal);
        // At 30.72 Msps, the useful symbol (33.33 us) ≈ 1024 samples.
        let n = cfg.samples_per_symbol(30_720_000.0);
        assert!((n as i64 - 1024).abs() <= 1, "got {n}");
    }
}
