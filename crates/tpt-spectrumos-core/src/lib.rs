//! Shared foundational types for the TPT-SpectrumOS baseband stack.
//!
//! This crate has no DSP logic of its own — it defines the vocabulary
//! (I/Q samples, error taxonomy, 5G numerology, timestamps) that every other
//! `tpt-spectrumos-*` crate builds on.
//!
//! # Examples
//!
//! ```
//! use tpt_spectrumos_core::IqSample;
//!
//! let a = IqSample::new(1.0, 2.0);
//! let b = IqSample::new(3.0, -1.0);
//! let sum = a + b;
//! assert_eq!(sum, IqSample::new(4.0, 1.0));
//! ```

pub mod numerology;

use numerology::SubcarrierSpacing;

/// A single complex baseband I/Q sample.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IqSample {
    /// In-phase component.
    pub i: f32,
    /// Quadrature component.
    pub q: f32,
}

impl IqSample {
    /// Construct a new I/Q sample.
    pub fn new(i: f32, q: f32) -> Self {
        Self { i, q }
    }

    /// Returns the magnitude (absolute value) of the complex sample.
    pub fn magnitude(&self) -> f32 {
        (self.i * self.i + self.q * self.q).sqrt()
    }

    /// Returns the complex conjugate of this sample.
    pub fn conjugate(&self) -> Self {
        Self::new(self.i, -self.q)
    }

    /// Element-wise scale by a real scalar.
    pub fn scale(&self, s: f32) -> Self {
        Self::new(self.i * s, self.q * s)
    }
}

impl core::ops::Add for IqSample {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.i + rhs.i, self.q + rhs.q)
    }
}

impl core::ops::Sub for IqSample {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.i - rhs.i, self.q - rhs.q)
    }
}

impl core::ops::Mul for IqSample {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        // (a + bi)(c + di) = (ac - bd) + (ad + bc)i
        Self::new(
            self.i * rhs.i - self.q * rhs.q,
            self.i * rhs.q + self.q * rhs.i,
        )
    }
}

/// Errors shared across the SpectrumOS stack.
///
/// Domain-specific variants are added here as each crate's implementation
/// lands (see `TODO.md`); this starts intentionally small.
#[derive(Debug, thiserror::Error)]
pub enum SpectrumError {
    /// A value fell outside the range required by the 3GPP numerology in use.
    #[error("invalid numerology parameter: {0}")]
    InvalidNumerology(&'static str),
    /// The requested FFT size is not a power of two.
    #[error("FFT size {0} is not a power of two")]
    InvalidFftSize(usize),
    /// A FEC operation failed (e.g. uncorrectable codeword).
    #[error("FEC decode failed: {0}")]
    FecError(&'static str),
    /// A fronthaul parse failed on malformed input.
    #[error("fronthaul parse error: {0}")]
    FronthaulError(&'static str),
    /// A caller-supplied argument violated a precondition (e.g. a bit count
    /// not aligned to a required block size).
    #[error("invalid input: {0}")]
    InvalidInput(&'static str),
    /// A runtime subsystem (tokio, thread pinning, etc.) failed.
    #[error("runtime error: {0}")]
    RuntimeError(&'static str),
    /// Placeholder for not-yet-implemented functionality.
    #[error("not yet implemented: {0}")]
    Unimplemented(&'static str),
}

/// Convenience `Result` alias used throughout the SpectrumOS stack.
pub type Result<T> = core::result::Result<T, SpectrumError>;

/// A monotonic sample-clock tick, used to timestamp I/Q buffers and
/// scheduling decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(pub u64);

impl Timestamp {
    /// The zero timestamp.
    pub const ZERO: Timestamp = Timestamp(0);

    /// Returns the timestamp advanced by `ticks` sample-clock ticks.
    pub fn add_ticks(&self, ticks: u64) -> Self {
        Timestamp(self.0.saturating_add(ticks))
    }

    /// Returns the (non-negative) number of ticks between `self` and `other`.
    ///
    /// Returns `None` if `other` is earlier than `self`.
    pub fn duration_since(&self, other: Timestamp) -> Option<u64> {
        self.0.checked_sub(other.0)
    }
}

impl core::ops::Add<u64> for Timestamp {
    type Output = Timestamp;
    fn add(self, rhs: u64) -> Timestamp {
        self.add_ticks(rhs)
    }
}

/// Subcarrier spacing expressed in Hz, handy for timing calculations.
pub fn scs_hz(scs: SubcarrierSpacing) -> u32 {
    match scs {
        SubcarrierSpacing::Khz15 => 15_000,
        SubcarrierSpacing::Khz30 => 30_000,
        SubcarrierSpacing::Khz60 => 60_000,
        SubcarrierSpacing::Khz120 => 120_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iq_arithmetic() {
        let a = IqSample::new(1.0, 2.0);
        let b = IqSample::new(3.0, -1.0);
        assert_eq!(a + b, IqSample::new(4.0, 1.0));
        assert_eq!(a - b, IqSample::new(-2.0, 3.0));
        assert_eq!(a * b, IqSample::new(5.0, 5.0));
    }

    #[test]
    fn iq_magnitude_and_conj() {
        let a = IqSample::new(3.0, 4.0);
        assert_eq!(a.magnitude(), 5.0);
        assert_eq!(a.conjugate(), IqSample::new(3.0, -4.0));
        assert_eq!(a.scale(2.0), IqSample::new(6.0, 8.0));
    }

    #[test]
    fn timestamp_duration() {
        let t0 = Timestamp(10);
        let t1 = Timestamp(25);
        assert_eq!(t1.duration_since(t0), Some(15));
        assert_eq!(t0.duration_since(t1), None);
        assert_eq!(t0 + 5, Timestamp(15));
        assert_eq!(t0.add_ticks(0), t0);
    }
}
