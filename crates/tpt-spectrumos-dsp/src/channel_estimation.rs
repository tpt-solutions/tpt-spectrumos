//! Channel estimation (least-squares pilot-based estimation).
//!
//! # Examples
//!
//! ```
//! use tpt_spectrumos_dsp::channel_estimation::least_squares_estimate;
//! use num_complex::Complex32;
//!
//! // Identity channel: received == known.
//! let known = vec![Complex32::new(1.0, 0.0), Complex32::new(1.0, 0.0)];
//! let received = known.clone();
//! let h = least_squares_estimate(&received, &known).unwrap();
//! for c in &h {
//!     assert!((c.re - 1.0).abs() < 1e-6);
//!     assert!((c.im).abs() < 1e-6);
//! }
//! ```

use num_complex::Complex32;
use tpt_spectrumos_core::{Result, SpectrumError};

/// Estimates the channel response from received pilot symbols and their
/// known transmitted values, using least-squares estimation.
///
/// For each subcarrier `k`, the least-squares channel estimate is
/// `H[k] = Y[k] / X[k]` where `Y` is the received pilot and `X` the known
/// transmitted pilot. Returns one estimate per element of `received`.
///
/// # Errors
/// Returns [`SpectrumError::InvalidInput`] if any known pilot has magnitude
/// zero (division by zero would produce `NaN`/`Inf`).
pub fn least_squares_estimate(
    received: &[Complex32],
    known: &[Complex32],
) -> Result<Vec<Complex32>> {
    if received.len() != known.len() {
        return Err(SpectrumError::InvalidInput(
            "received and known pilots must be the same length",
        ));
    }
    for x in known.iter() {
        if x.norm() == 0.0 {
            return Err(SpectrumError::InvalidInput(
                "known pilot is zero; division would produce NaN",
            ));
        }
    }
    Ok(received
        .iter()
        .zip(known.iter())
        .map(|(y, x)| y / *x)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_complex::Complex32;

    #[test]
    fn identity_channel() {
        let known = vec![
            Complex32::new(1.0, 0.0),
            Complex32::new(0.0, 1.0),
            Complex32::new(2.0, 0.0),
        ];
        let received = known.clone();
        let h = least_squares_estimate(&received, &known).unwrap();
        for (est, x) in h.iter().zip(known.iter()) {
            assert!((est.re - 1.0).abs() < 1e-6);
            assert!((est.im).abs() < 1e-6);
            let _ = x;
        }
    }

    #[test]
    fn scaling_channel() {
        // Channel multiplies every subcarrier by 2 + 0i.
        let known = vec![
            Complex32::new(1.0, 0.0),
            Complex32::new(0.0, 1.0),
            Complex32::new(-1.0, 1.0),
        ];
        let received: Vec<Complex32> = known.iter().map(|x| x * Complex32::new(2.0, 0.0)).collect();
        let h = least_squares_estimate(&received, &known).unwrap();
        for est in &h {
            assert!((est.re - 2.0).abs() < 1e-6);
            assert!((est.im).abs() < 1e-6);
        }
    }

    #[test]
    fn zero_pilot_rejected() {
        let known = vec![
            Complex32::new(1.0, 0.0),
            Complex32::new(0.0, 0.0),
            Complex32::new(2.0, 0.0),
        ];
        let received = known.clone();
        let result = least_squares_estimate(&received, &known);
        assert!(result.is_err(), "should reject zero pilot");
    }
}
