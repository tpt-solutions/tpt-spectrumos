//! Test-only helpers for the TPT-SpectrumOS stack: a naive O(N²) DFT oracle,
//! AWGN noise injection, and known-channel fixtures used by the `dsp`, `fec`,
//! and `phy` crates' validation suites.
//!
//! This crate is marked `publish = false`; it is an internal test dependency
//! only.

// The naive O(N²) oracle indexes its output buffer by position intentionally.
#![allow(clippy::needless_range_loop)]

use num_complex::Complex32;

/// Naive O(N²) discrete Fourier transform (reference oracle).
///
/// Computes `X[k] = sum_n x[n] * exp(-2πi k n / N)` for every `k`. Used to
/// validate the radix-2 FFT implementations in `tpt-spectrumos-dsp`.
pub fn naive_dft(input: &[Complex32]) -> Vec<Complex32> {
    let n = input.len();
    let mut out = vec![Complex32::new(0.0, 0.0); n];
    for k in 0..n {
        let mut acc = Complex32::new(0.0, 0.0);
        for (nn, x) in input.iter().enumerate() {
            let angle = -2.0 * core::f32::consts::PI * k as f32 * nn as f32 / n as f32;
            let tw = Complex32::new(angle.cos(), angle.sin());
            acc += *x * tw;
        }
        out[k] = acc;
    }
    out
}

/// Inverse naive DFT (oracle for inverse FFT).
pub fn naive_idft(input: &[Complex32]) -> Vec<Complex32> {
    let n = input.len();
    let mut out = vec![Complex32::new(0.0, 0.0); n];
    for k in 0..n {
        let mut acc = Complex32::new(0.0, 0.0);
        for (nn, x) in input.iter().enumerate() {
            let angle = 2.0 * core::f32::consts::PI * k as f32 * nn as f32 / n as f32;
            let tw = Complex32::new(angle.cos(), angle.sin());
            acc += *x * tw;
        }
        out[k] = acc / (n as f32);
    }
    out
}

/// A simple, deterministic xorshift RNG so tests need no external crates.
#[derive(Debug, Clone)]
pub struct XorShift {
    state: u64,
}

impl XorShift {
    /// Create a generator seeded with a non-zero value.
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E3779B97F4A7C15 } else { seed },
        }
    }

    /// Next `u32` from the generator.
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        (x >> 32) as u32 ^ (x as u32)
    }

    /// Next `f32` uniformly in `(-1, 1)`.
    pub fn next_unit(&mut self) -> f32 {
        // Box-Muller would need a pair; use uniform for simplicity here.
        (self.next_u32() as f32) / (u32::MAX as f32) * 2.0 - 1.0
    }

    /// Standard normal sample via the Box-Muller transform.
    pub fn next_normal(&mut self) -> f32 {
        let u1 = (self.next_u32() as f32 + 1.0) / ((u32::MAX as f32) + 2.0);
        let u2 = (self.next_u32() as f32 + 1.0) / ((u32::MAX as f32) + 2.0);
        let mag = (-2.0 * u1.ln()).sqrt();
        mag * (2.0 * core::f32::consts::PI * u2).cos()
    }
}

/// A synthetic known channel: a fixed per-subcarrier complex gain plus an
/// optional AWGN noise term (per-sample standard deviation `noise_sigma`).
pub struct KnownChannel {
    /// Complex gain applied to every subcarrier.
    pub gain: Complex32,
    /// AWGN standard deviation (0.0 for a noiseless channel).
    pub noise_sigma: f32,
}

impl KnownChannel {
    /// Apply the channel to a received symbol vector, adding AWGN noise drawn
    /// from `rng` when `noise_sigma > 0`.
    pub fn apply(&self, received: &[Complex32], rng: &mut XorShift) -> Vec<Complex32> {
        received
            .iter()
            .map(|x| {
                let mut y = *x * self.gain;
                if self.noise_sigma > 0.0 {
                    y.re += rng.next_normal() * self.noise_sigma;
                    y.im += rng.next_normal() * self.noise_sigma;
                }
                y
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oracle_dc() {
        let input: Vec<Complex32> = (0..8).map(|i| Complex32::new(i as f32, 0.0)).collect();
        let x = naive_dft(&input);
        // DC bin == sum of inputs.
        assert!((x[0].re - 28.0).abs() < 1e-4);
        // All other bins sum to zero for a linear ramp? Not generally; just check finite.
        for c in &x {
            assert!(c.re.is_finite() && c.im.is_finite());
        }
    }

    #[test]
    fn oracle_roundtrip() {
        let input: Vec<Complex32> = (0..16)
            .map(|i| Complex32::new((i % 5) as f32, (i % 2) as f32))
            .collect();
        let f = naive_dft(&input);
        let r = naive_idft(&f);
        for (a, b) in r.iter().zip(input.iter()) {
            assert!((a.re - b.re).abs() < 1e-3);
            assert!((a.im - b.im).abs() < 1e-3);
        }
    }

    #[test]
    fn channel_identity_noiseless() {
        let mut rng = XorShift::new(1);
        let ch = KnownChannel {
            gain: Complex32::new(1.0, 0.0),
            noise_sigma: 0.0,
        };
        let v = vec![Complex32::new(2.0, 3.0); 4];
        let out = ch.apply(&v, &mut rng);
        for (a, b) in out.iter().zip(v.iter()) {
            assert_eq!(a, b);
        }
    }
}
