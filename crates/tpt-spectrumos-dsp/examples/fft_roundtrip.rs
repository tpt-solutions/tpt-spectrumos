//! FFT/IFFT round-trip example.
//!
//! Demonstrates the radix-2 FFT by transforming a signal to the frequency
//! domain and back, verifying the round-trip is lossless.
//!
//! Run with: `cargo run --example fft_roundtrip`

use num_complex::Complex32;
use tpt_spectrumos_dsp::fft::Radix2Fft;
use tpt_spectrumos_dsp::FftEngine;

fn main() {
    const N: usize = 64;
    let fft = Radix2Fft::<N>;

    // Build a test signal: sum of two sinusoids.
    let mut signal = [Complex32::new(0.0, 0.0); N];
    for (i, s) in signal.iter_mut().enumerate() {
        let t = i as f32 / N as f32;
        s.re = (2.0 * core::f32::consts::PI * 3.0 * t).cos()
            + 0.5 * (2.0 * core::f32::consts::PI * 7.0 * t).sin();
    }

    // Forward FFT.
    let mut freq = signal;
    fft.forward(&mut freq);

    // Show the strongest frequency bins.
    let mut magnitudes: Vec<(usize, f32)> = freq
        .iter()
        .enumerate()
        .map(|(k, c)| (k, c.norm()))
        .collect();
    magnitudes.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    println!("Top 5 frequency bins:");
    for (k, mag) in magnitudes.iter().take(5) {
        println!("  bin {k:3}: magnitude {mag:.4}");
    }

    // Inverse FFT should recover the original signal.
    fft.inverse(&mut freq);
    let max_error: f32 = signal
        .iter()
        .zip(freq.iter())
        .map(|(a, b)| (a - b).norm())
        .fold(0.0f32, f32::max);
    println!("\nRound-trip max error: {max_error:.2e}");
    assert!(max_error < 1e-4, "FFT round-trip error too large");
    println!("OK — lossless round-trip verified.");
}
