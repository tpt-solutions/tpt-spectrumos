//! Windowing functions (Hann, Hamming) applied before FFT analysis.
//!
//! # Examples
//!
//! ```
//! use tpt_spectrumos_dsp::window::apply_hann;
//!
//! let mut s = vec![1.0f32; 4];
//! apply_hann(&mut s);
//! // Endpoints of a Hann window are zero.
//! assert_eq!(s[0], 0.0);
//! assert_eq!(s[3], 0.0);
//! ```

/// Applies a Hann window in place to `samples`.
pub fn apply_hann(samples: &mut [f32]) {
    let n = samples.len();
    if n < 2 {
        return;
    }
    for (i, s) in samples.iter_mut().enumerate() {
        let w = 0.5 * (1.0 - (2.0 * core::f32::consts::PI * i as f32 / (n - 1) as f32).cos());
        *s *= w;
    }
}

/// Applies a Hamming window in place to `samples`.
pub fn apply_hamming(samples: &mut [f32]) {
    let n = samples.len();
    if n < 2 {
        return;
    }
    for (i, s) in samples.iter_mut().enumerate() {
        let w = 0.54 - 0.46 * (2.0 * core::f32::consts::PI * i as f32 / (n - 1) as f32).cos();
        *s *= w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_endpoints_zero() {
        let mut s = vec![1.0f32; 8];
        apply_hann(&mut s);
        assert_eq!(s[0], 0.0);
        assert_eq!(s[7], 0.0);
        // For N=8 the symmetric Hann peak is at i=3 and i=4:
        // w[4] = 0.5*(1 - cos(2*pi*4/7)) ≈ 0.9505.
        assert!((s[4] - 0.950484).abs() < 1e-4);
    }

    #[test]
    fn hann_reference_value() {
        // For N=4 symmetric Hann: w[i] = 0.5*(1 - cos(2*pi*i/3)).
        //   w[1] = w[2] = 0.5*(1 - cos(120°)) = 0.5*(1.5) = 0.75.
        let mut s = vec![1.0f32; 4];
        apply_hann(&mut s);
        assert!((s[1] - 0.75).abs() < 1e-6);
        assert!((s[2] - 0.75).abs() < 1e-6);
    }

    #[test]
    fn hamming_reference_value() {
        // For N=4 symmetric Hamming: w[i] = 0.54 - 0.46*cos(2*pi*i/3).
        //   w[1] = w[2] = 0.54 - 0.46*cos(120°) = 0.54 + 0.23 = 0.77.
        let mut s = vec![1.0f32; 4];
        apply_hamming(&mut s);
        assert!((s[1] - 0.77).abs() < 1e-6);
        assert!((s[2] - 0.77).abs() < 1e-6);
    }
}
