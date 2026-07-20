//! Radix-2 Cooley-Tukey FFT implementation.
//!
//! [`Radix2Fft`] is the reference, const-generic scalar implementation that
//! the SIMD backends (Avx2Backend, and Avx512Backend behind the
//! `avx512` feature) are validated against. `N` must be a power of two.
//!
//! # Examples
//!
//! ```
//! use tpt_spectrumos_dsp::fft::Radix2Fft;
//! use tpt_spectrumos_dsp::FftEngine;
//! use num_complex::Complex32;
//!
//! let fft = Radix2Fft::<8>;
//! let mut buf = [Complex32::new(0.0, 0.0); 8];
//! for (i, s) in buf.iter_mut().enumerate() {
//!     *s = Complex32::new(i as f32, 0.0);
//! }
//! fft.forward(&mut buf);
//! // DC bin holds the sum of the inputs.
//! assert!((buf[0].re - 28.0).abs() < 1e-4);
//! ```

use crate::FftEngine;
use num_complex::Complex32;

/// Returns `true` if `n` is a power of two.
pub fn is_power_of_two(n: usize) -> bool {
    n != 0 && (n & (n - 1)) == 0
}

/// Scalar, const-generic radix-2 FFT engine.
///
/// `N` must be a power of two. This is the reference implementation that
/// SIMD backends are validated against.
pub struct Radix2Fft<const N: usize>;

/// Precomputed twiddle factors for a radix-2 FFT of size `N`.
///
/// Built once and reused across calls to avoid `sin`/`cos` per butterfly.
pub struct Twiddles {
    forward: Vec<Complex32>,
    inverse: Vec<Complex32>,
}

impl Twiddles {
    /// Build the twiddle tables for size `N` (must be a power of two > 1).
    pub fn new(n: usize) -> Self {
        assert!(is_power_of_two(n) && n > 1, "N must be a power of two > 1");
        let mut forward = vec![Complex32::new(0.0, 0.0); n / 2];
        let mut inverse = vec![Complex32::new(0.0, 0.0); n / 2];
        for (k, (f, inv)) in forward.iter_mut().zip(inverse.iter_mut()).enumerate() {
            let angle = -2.0 * core::f32::consts::PI * k as f32 / n as f32;
            *f = Complex32::new(angle.cos(), angle.sin());
            *inv = Complex32::new(angle.cos(), -angle.sin());
        }
        Self { forward, inverse }
    }
}

impl<const N: usize> Radix2Fft<N> {
    fn fft(buf: &mut [Complex32; N], tw: &[Complex32], _inverse: bool) {
        debug_assert!(is_power_of_two(N));
        // Bit-reversal permutation.
        let mut j = 0usize;
        for i in 1..N {
            let mut bit = N >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                buf.swap(i, j);
            }
        }

        let mut len = 2;
        while len <= N {
            let half = len / 2;
            let step = N / len;
            let mut i = 0;
            while i < N {
                for k in 0..half {
                    let w = tw[step * k];
                    let u = buf[i + k];
                    let v = buf[i + k + half] * w;
                    buf[i + k] = u + v;
                    buf[i + k + half] = u - v;
                }
                i += len;
            }
            len <<= 1;
        }
    }
}

impl<const N: usize> FftEngine<N> for Radix2Fft<N> {
    fn forward(&self, buf: &mut [Complex32; N]) {
        if !is_power_of_two(N) {
            return;
        }
        if N <= 1 {
            return;
        }
        let tw = Twiddles::new(N);
        Self::fft(buf, &tw.forward, false);
    }

    fn inverse(&self, buf: &mut [Complex32; N]) {
        if !is_power_of_two(N) {
            return;
        }
        if N <= 1 {
            return;
        }
        let tw = Twiddles::new(N);
        Self::fft(buf, &tw.inverse, true);
        let scale = 1.0 / N as f32;
        for s in buf.iter_mut() {
            *s *= scale;
        }
    }
}

/// Shared scalar fallback used by the SIMD engines for small transforms that
/// do not fill a full SIMD vector. Mirrors [`Radix2Fft`] exactly.
pub(crate) fn scalar_fallback<const N: usize>(buf: &mut [Complex32; N], inverse: bool) {
    if !is_power_of_two(N) || N <= 1 {
        return;
    }
    let tw = Twiddles::new(N);
    Radix2Fft::<N>::fft(
        buf,
        if inverse { &tw.inverse } else { &tw.forward },
        inverse,
    );
    if inverse {
        let scale = 1.0 / N as f32;
        for s in buf.iter_mut() {
            *s *= scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_complex::Complex32;

    // Generic helper parameterized by const N.
    fn roundtrip_n<const N: usize>() {
        let mut input = [Complex32::new(0.0, 0.0); N];
        for (i, s) in input.iter_mut().enumerate() {
            *s = Complex32::new((i % 7) as f32, (i % 3) as f32);
        }
        let original = input;
        let fft = Radix2Fft::<N>;
        let mut buf = original;
        fft.forward(&mut buf);
        fft.inverse(&mut buf);
        for (a, b) in buf.iter().zip(original.iter()) {
            assert!((a.re - b.re).abs() < 1e-3, "re mismatch {a:?} vs {b:?}");
            assert!((a.im - b.im).abs() < 1e-3, "im mismatch {a:?} vs {b:?}");
        }
    }

    #[test]
    fn roundtrip_4() {
        roundtrip_n::<4>();
    }
    #[test]
    fn roundtrip_8() {
        roundtrip_n::<8>();
    }
    #[test]
    fn roundtrip_16() {
        roundtrip_n::<16>();
    }
    #[test]
    fn roundtrip_1024() {
        roundtrip_n::<1024>();
    }

    #[test]
    fn dc_bin_is_sum() {
        let mut buf = [Complex32::new(0.0, 0.0); 4];
        buf[0] = Complex32::new(1.0, 0.0);
        buf[1] = Complex32::new(2.0, 0.0);
        buf[2] = Complex32::new(3.0, 0.0);
        buf[3] = Complex32::new(4.0, 0.0);
        Radix2Fft::<4>.forward(&mut buf);
        assert!((buf[0].re - 10.0).abs() < 1e-4);
    }

    #[test]
    fn impulse_is_uniform() {
        let mut buf = [Complex32::new(0.0, 0.0); 8];
        buf[0] = Complex32::new(1.0, 0.0);
        Radix2Fft::<8>.forward(&mut buf);
        for s in buf.iter() {
            assert!((s.re - 1.0).abs() < 1e-4);
            assert!((s.im).abs() < 1e-4);
        }
    }
}

#[cfg(test)]
mod oracle_tests {
    use super::*;
    use num_complex::Complex32;
    use proptest::prelude::*;
    use tpt_spectrumos_testkit::{naive_dft, naive_idft};

    /// Validate `Radix2Fft::forward` against the naive O(N²) DFT oracle across
    /// power-of-two sizes.
    fn check_against_oracle(n: usize) {
        assert!(is_power_of_two(n));
        let mut rng = tpt_spectrumos_testkit::XorShift::new(n as u64 + 1);
        let input: Vec<Complex32> = (0..n)
            .map(|_| Complex32::new(rng.next_unit(), rng.next_unit()))
            .collect();
        let oracle = naive_dft(&input);
        match n {
            4 => check_oracle_n::<4>(&input, &oracle),
            8 => check_oracle_n::<8>(&input, &oracle),
            16 => check_oracle_n::<16>(&input, &oracle),
            64 => check_oracle_n::<64>(&input, &oracle),
            256 => check_oracle_n::<256>(&input, &oracle),
            1024 => check_oracle_n::<1024>(&input, &oracle),
            _ => unreachable!(),
        }
    }

    fn check_oracle_n<const N: usize>(input: &[Complex32], oracle: &[Complex32]) {
        let mut buf = [Complex32::new(0.0, 0.0); N];
        buf.copy_from_slice(input);
        Radix2Fft::<N>.forward(&mut buf);
        for (got, want) in buf.iter().zip(oracle.iter()) {
            // f32 accumulation diverges from the O(N²) oracle by up to a few
            // hundredths at N=1024; the round-trip tests enforce tighter
            // correctness on the FFT itself.
            let tol = if N >= 1024 { 5e-2 } else { 1e-2 };
            assert!((got.re - want.re).abs() < tol, "re {got:?} vs {want:?}");
            assert!((got.im - want.im).abs() < tol, "im {got:?} vs {want:?}");
        }
    }

    #[test]
    fn oracle_4() {
        check_against_oracle(4);
    }
    #[test]
    fn oracle_8() {
        check_against_oracle(8);
    }
    #[test]
    fn oracle_16() {
        check_against_oracle(16);
    }
    #[test]
    fn oracle_64() {
        check_against_oracle(64);
    }
    #[test]
    fn oracle_256() {
        check_against_oracle(256);
    }
    #[test]
    fn oracle_1024() {
        check_against_oracle(1024);
    }

    #[test]
    fn inverse_oracle_1024() {
        let n = 1024usize;
        let mut rng = tpt_spectrumos_testkit::XorShift::new(7);
        let input: Vec<Complex32> = (0..n)
            .map(|_| Complex32::new(rng.next_unit(), rng.next_unit()))
            .collect();
        let mut buf = [Complex32::new(0.0, 0.0); 1024];
        buf.copy_from_slice(&input);
        Radix2Fft::<1024>.forward(&mut buf);
        Radix2Fft::<1024>.inverse(&mut buf);
        let oracle = naive_idft(&naive_dft(&input));
        for (got, want) in buf.iter().zip(oracle.iter()) {
            assert!((got.re - want.re).abs() < 1e-2);
            assert!((got.im - want.im).abs() < 1e-2);
        }
    }

    proptest! {
        /// `IFFT(FFT(x)) ≈ x` within float tolerance.
        #[test]
        fn fft_ifft_roundtrip(mut re in proptest::collection::vec(-1.0f32..1.0, 1..33),
                                                mut im in proptest::collection::vec(-1.0f32..1.0, 1..33)) {
            let n = re.len().next_power_of_two().max(2);
            re.resize(n, 0.0);
            im.resize(n, 0.0);
            let input: Vec<Complex32> = re.iter().zip(im.iter()).map(|(r, i)| Complex32::new(*r, *i)).collect();
            match n {
                2 => roundtrip_n::<2>(&input),
                4 => roundtrip_n::<4>(&input),
                8 => roundtrip_n::<8>(&input),
                16 => roundtrip_n::<16>(&input),
                32 => roundtrip_n::<32>(&input),
                _ => unreachable!(),
            }
        }
    }

    fn roundtrip_n<const N: usize>(input: &[Complex32]) {
        let mut buf = [Complex32::new(0.0, 0.0); N];
        buf.copy_from_slice(input);
        Radix2Fft::<N>.forward(&mut buf);
        Radix2Fft::<N>.inverse(&mut buf);
        for (got, want) in buf.iter().zip(input.iter()) {
            assert!(
                (got.re - want.re).abs() < 1e-3,
                "re {} vs {}",
                got.re,
                want.re
            );
            assert!(
                (got.im - want.im).abs() < 1e-3,
                "im {} vs {}",
                got.im,
                want.im
            );
        }
    }
}
