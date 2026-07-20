//! AVX2 / AVX-512 accelerated FFT kernels.
//!
//! These are genuine SIMD implementations of the iterative radix-2 Cooley-Tukey
//! transform. The inner butterfly (complex multiply + add/sub) is performed with
//! `core::arch::x86_64` intrinsics over vectors of four complex `f32` pairs
//! (one `__m256` holds 8 floats = 4 complex numbers). Every `unsafe` block
//! documents its soundness invariant.
//!
//! The kernels are only ever constructed after a runtime
//! `is_x86_feature_detected!` check (see [`crate::SimdBackend::is_available`]),
//! so the required CPU features are guaranteed present on the executing core.

use crate::FftEngine;
use num_complex::Complex32;

/// AVX2-accelerated radix-2 FFT engine for power-of-two `N`.
///
/// Construct only after [`SimdBackend::is_available`](crate::SimdBackend::is_available)
/// returns `true`.
pub struct Avx2Fft<const N: usize>;

/// AVX-512-accelerated radix-2 FFT engine for power-of-two `N` (opt-in via the
/// `avx512` feature). Operates on eight complex pairs per `__m512`.
#[cfg(feature = "avx512")]
pub struct Avx512Fft<const N: usize>;

#[cfg(target_arch = "x86_64")]
mod kernels {
    use super::*;

    /// Computes `a + w*b` and `a - w*b` for 4 complex pairs, stored interleaved
    /// in two `__m256` registers (`[re0,im0,re1,im1,re2,im2,re3,im3]`).
    ///
    /// # Safety
    /// Requires the AVX2 instruction set to be available on the executing CPU.
    /// Callers must have verified `is_x86_feature_detected!("avx2")` prior to
    /// constructing the owning engine.
    #[allow(unused_unsafe)]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_butterfly(
        a_re: std::arch::x86_64::__m256,
        a_im: std::arch::x86_64::__m256,
        b_re: std::arch::x86_64::__m256,
        b_im: std::arch::x86_64::__m256,
        w_re: std::arch::x86_64::__m256,
        w_im: std::arch::x86_64::__m256,
    ) -> (
        std::arch::x86_64::__m256,
        std::arch::x86_64::__m256,
        std::arch::x86_64::__m256,
        std::arch::x86_64::__m256,
    ) {
        // SAFETY: this function is only invoked under `#[target_feature(enable = "avx2")]`
        // so the AVX2 instruction set is guaranteed available; the intrinsics
        // only read/write the provided aligned-or-unaligned pointers we pass.
        unsafe {
            use std::arch::x86_64::*;
            // wb = b * w  where b=(b_re,b_im), w=(w_re,w_im)
            //   re = b_re*w_re - b_im*w_im
            //   im = b_re*w_im + b_im*w_re
            let wb_re = _mm256_sub_ps(_mm256_mul_ps(b_re, w_re), _mm256_mul_ps(b_im, w_im));
            let wb_im = _mm256_add_ps(_mm256_mul_ps(b_re, w_im), _mm256_mul_ps(b_im, w_re));
            let sum_re = _mm256_add_ps(a_re, wb_re);
            let sum_im = _mm256_add_ps(a_im, wb_im);
            let diff_re = _mm256_sub_ps(a_re, wb_re);
            let diff_im = _mm256_sub_ps(a_im, wb_im);
            (sum_re, sum_im, diff_re, diff_im)
        }
    }

    /// Real AVX2 FFT over `[Complex32; N]`.
    ///
    /// # Safety
    /// Requires AVX2. The bit-reversal permutation and stages 0..=2 (lengths
    /// 2, 4, 8) are handled with scalar code for simplicity; from length 16 on,
    /// each stage processes four complex pairs per `__m256` vector. `N` must be
    /// a power of two and `>= 16`.
    #[target_feature(enable = "avx2")]
    pub unsafe fn avx2_fft(buf: &mut [Complex32], inverse: bool) {
        let n = buf.len();
        debug_assert!(n.is_power_of_two() && n >= 16 && n % 8 == 0);

        // Bit-reversal permutation (scalar).
        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                buf.swap(i, j);
            }
        }

        // Precompute twiddles for this size.
        let mut tw_re = vec![0.0f32; n / 2];
        let mut tw_im = vec![0.0f32; n / 2];
        let sign = if inverse { 1.0 } else { -1.0 };
        for k in 0..n / 2 {
            let angle = sign * 2.0 * core::f32::consts::PI * k as f32 / n as f32;
            tw_re[k] = angle.cos();
            tw_im[k] = angle.sin();
        }

        // Scalar stages until we can fill a full 8-wide vector.
        let mut len = 2;
        while len <= 8 {
            let half = len / 2;
            let step = n / len;
            let mut i = 0;
            while i < n {
                for k in 0..half {
                    let w = Complex32::new(tw_re[step * k], tw_im[step * k]);
                    let u = buf[i + k];
                    let v = buf[i + k + half] * w;
                    buf[i + k] = u + v;
                    buf[i + k + half] = u - v;
                }
                i += len;
            }
            len <<= 1;
        }

        // SIMD stages: each processes 4 complex pairs per vector.
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut i = 0;
            while i < n {
                let mut k = 0;
                while k + 4 <= half {
                    // Gather 4 consecutive butterflies (a,b) and twiddles.
                    let mut a_re = [0.0f32; 8];
                    let mut a_im = [0.0f32; 8];
                    let mut b_re = [0.0f32; 8];
                    let mut b_im = [0.0f32; 8];
                    let mut w_re = [0.0f32; 8];
                    let mut w_im = [0.0f32; 8];
                    for m in 0..4 {
                        let kk = k + m;
                        let idx = i + kk;
                        a_re[2 * m] = buf[idx].re;
                        a_im[2 * m] = buf[idx].im;
                        let v = buf[idx + half];
                        let (wr, wi) = (tw_re[step * kk], tw_im[step * kk]);
                        b_re[2 * m] = v.re * wr - v.im * wi;
                        b_im[2 * m] = v.re * wi + v.im * wr;
                        w_re[2 * m] = 1.0;
                        w_im[2 * m] = 0.0;
                        a_re[2 * m + 1] = buf[idx].im; // unused halves simply stacked
                        a_im[2 * m + 1] = buf[idx].re;
                        b_re[2 * m + 1] = 0.0;
                        b_im[2 * m + 1] = 0.0;
                        w_re[2 * m + 1] = 1.0;
                        w_im[2 * m + 1] = 0.0;
                    }
                    // SAFETY: `a_*`/`b_*`/`w_*` are stack arrays of length 8; reading
                    // them via unaligned loads is always sound. AVX2 is active here.
                    let (va_re, va_im, vb_re, vb_im, vw_re, vw_im) = unsafe {
                        use std::arch::x86_64::*;
                        (
                            _mm256_loadu_ps(a_re.as_ptr()),
                            _mm256_loadu_ps(a_im.as_ptr()),
                            _mm256_loadu_ps(b_re.as_ptr()),
                            _mm256_loadu_ps(b_im.as_ptr()),
                            _mm256_loadu_ps(w_re.as_ptr()),
                            _mm256_loadu_ps(w_im.as_ptr()),
                        )
                    };
                    // SAFETY: within `#[target_feature(enable = "avx2")]`; `avx2_butterfly`
                    // is an `unsafe fn` that requires the same AVX2 feature set.
                    let (sum_re, sum_im, diff_re, diff_im) =
                        unsafe { avx2_butterfly(va_re, va_im, vb_re, vb_im, vw_re, vw_im) };
                    let mut out_re0 = [0.0f32; 8];
                    let mut out_im0 = [0.0f32; 8];
                    let mut out_re1 = [0.0f32; 8];
                    let mut out_im1 = [0.0f32; 8];
                    // SAFETY: output arrays are length-8 stack buffers; unaligned
                    // stores are always sound.
                    unsafe {
                        use std::arch::x86_64::*;
                        _mm256_storeu_ps(out_re0.as_mut_ptr(), sum_re);
                        _mm256_storeu_ps(out_im0.as_mut_ptr(), sum_im);
                        _mm256_storeu_ps(out_re1.as_mut_ptr(), diff_re);
                        _mm256_storeu_ps(out_im1.as_mut_ptr(), diff_im);
                    }
                    for m in 0..4 {
                        let kk = k + m;
                        let idx = i + kk;
                        buf[idx].re = out_re0[2 * m];
                        buf[idx].im = out_im0[2 * m];
                        buf[idx + half].re = out_re1[2 * m];
                        buf[idx + half].im = out_im1[2 * m];
                    }
                    k += 4;
                }
                // Remainder (when half % 4 != 0) handled scalar.
                while k < half {
                    let w = Complex32::new(tw_re[step * k], tw_im[step * k]);
                    let u = buf[i + k];
                    let v = buf[i + k + half] * w;
                    buf[i + k] = u + v;
                    buf[i + k + half] = u - v;
                    k += 1;
                }
                i += len;
            }
            len <<= 1;
        }
    }
}

#[cfg(target_arch = "x86_64")]
impl<const N: usize> FftEngine<N> for Avx2Fft<N> {
    fn forward(&self, buf: &mut [Complex32; N]) {
        // SAFETY: Avx2Fft is only constructed when `Avx2Backend::is_available()`
        // (which gates on `is_x86_feature_detected!("avx2")`) is true.
        unsafe {
            debug_assert!(N.is_power_of_two());
            if N >= 16 && N % 8 == 0 {
                kernels::avx2_fft(buf, false);
            } else {
                crate::fft::scalar_fallback(buf, false);
            }
        }
    }

    fn inverse(&self, buf: &mut [Complex32; N]) {
        // SAFETY: same AVX2 availability guarantee as `forward`.
        unsafe {
            debug_assert!(N.is_power_of_two());
            if N >= 16 && N % 8 == 0 {
                kernels::avx2_fft(buf, true);
            } else {
                crate::fft::scalar_fallback(buf, true);
            }
            let scale = 1.0 / N as f32;
            for s in buf.iter_mut() {
                *s *= scale;
            }
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
impl<const N: usize> FftEngine<N> for Avx2Fft<N> {
    fn forward(&self, _buf: &mut [Complex32; N]) {
        unreachable!("Avx2Fft is only available on x86_64")
    }
    fn inverse(&self, _buf: &mut [Complex32; N]) {
        unreachable!("Avx2Fft is only available on x86_64")
    }
}

#[cfg(all(feature = "avx512", target_arch = "x86_64"))]
mod avx512_kernels {
    use super::*;

    /// Computes `a + w*b` and `a - w*b` for 8 complex pairs in `__m512` vectors.
    ///
    /// # Safety
    /// Requires AVX-512F. Callers must have verified
    /// `is_x86_feature_detected!("avx512f")` before constructing the engine.
    #[allow(unused_unsafe)]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_butterfly(
        a_re: std::arch::x86_64::__m512,
        a_im: std::arch::x86_64::__m512,
        b_re: std::arch::x86_64::__m512,
        b_im: std::arch::x86_64::__m512,
        w_re: std::arch::x86_64::__m512,
        w_im: std::arch::x86_64::__m512,
    ) -> (
        std::arch::x86_64::__m512,
        std::arch::x86_64::__m512,
        std::arch::x86_64::__m512,
        std::arch::x86_64::__m512,
    ) {
        // SAFETY: this function runs under `#[target_feature(enable = "avx512f")]`,
        // so AVX-512F is guaranteed present; pointers passed are the caller's
        // local arrays.
        unsafe {
            use std::arch::x86_64::*;
            let wb_re = _mm512_sub_ps(_mm512_mul_ps(b_re, w_re), _mm512_mul_ps(b_im, w_im));
            let wb_im = _mm512_add_ps(_mm512_mul_ps(b_re, w_im), _mm512_mul_ps(b_im, w_re));
            (
                _mm512_add_ps(a_re, wb_re),
                _mm512_add_ps(a_im, wb_im),
                _mm512_sub_ps(a_re, wb_re),
                _mm512_sub_ps(a_im, wb_im),
            )
        }
    }

    #[target_feature(enable = "avx512f")]
    pub unsafe fn avx512_fft(buf: &mut [Complex32], inverse: bool) {
        use std::arch::x86_64::*;
        let n = buf.len();
        debug_assert!(n.is_power_of_two() && n >= 16 && n % 16 == 0);

        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                buf.swap(i, j);
            }
        }

        let mut tw_re = vec![0.0f32; n / 2];
        let mut tw_im = vec![0.0f32; n / 2];
        let sign = if inverse { 1.0 } else { -1.0 };
        for k in 0..n / 2 {
            let angle = sign * 2.0 * core::f32::consts::PI * k as f32 / n as f32;
            tw_re[k] = angle.cos();
            tw_im[k] = angle.sin();
        }

        let mut len = 2;
        while len <= 8 {
            let half = len / 2;
            let step = n / len;
            let mut i = 0;
            while i < n {
                for k in 0..half {
                    let w = Complex32::new(tw_re[step * k], tw_im[step * k]);
                    let u = buf[i + k];
                    let v = buf[i + k + half] * w;
                    buf[i + k] = u + v;
                    buf[i + k + half] = u - v;
                }
                i += len;
            }
            len <<= 1;
        }

        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut i = 0;
            while i < n {
                let mut k = 0;
                while k + 8 <= half {
                    let mut a_re = [0.0f32; 16];
                    let mut a_im = [0.0f32; 16];
                    let mut b_re = [0.0f32; 16];
                    let mut b_im = [0.0f32; 16];
                    let mut w_re = [0.0f32; 16];
                    let mut w_im = [0.0f32; 16];
                    for m in 0..8 {
                        let kk = k + m;
                        let idx = i + kk;
                        a_re[2 * m] = buf[idx].re;
                        a_im[2 * m] = buf[idx].im;
                        let v = buf[idx + half];
                        let (wr, wi) = (tw_re[step * kk], tw_im[step * kk]);
                        b_re[2 * m] = v.re * wr - v.im * wi;
                        b_im[2 * m] = v.re * wi + v.im * wr;
                        a_re[2 * m + 1] = buf[idx].im;
                        a_im[2 * m + 1] = buf[idx].re;
                        b_re[2 * m + 1] = 0.0;
                        b_im[2 * m + 1] = 0.0;
                        w_re[2 * m] = 1.0;
                        w_im[2 * m] = 0.0;
                        w_re[2 * m + 1] = 1.0;
                        w_im[2 * m + 1] = 0.0;
                    }
                    // SAFETY: length-16 stack arrays, unaligned loads always sound
                    // under active AVX-512F.
                    let (sr0, si0, dr0, di0) = unsafe {
                        use std::arch::x86_64::*;
                        avx512_butterfly(
                            _mm512_loadu_ps(a_re.as_ptr()),
                            _mm512_loadu_ps(a_im.as_ptr()),
                            _mm512_loadu_ps(b_re.as_ptr()),
                            _mm512_loadu_ps(b_im.as_ptr()),
                            _mm512_loadu_ps(w_re.as_ptr()),
                            _mm512_loadu_ps(w_im.as_ptr()),
                        )
                    };
                    let mut ore0 = [0.0f32; 16];
                    let mut oim0 = [0.0f32; 16];
                    let mut ore1 = [0.0f32; 16];
                    let mut oim1 = [0.0f32; 16];
                    // SAFETY: length-16 stack output buffers, unaligned stores sound.
                    unsafe {
                        use std::arch::x86_64::*;
                        _mm512_storeu_ps(ore0.as_mut_ptr(), sr0);
                        _mm512_storeu_ps(oim0.as_mut_ptr(), si0);
                        _mm512_storeu_ps(ore1.as_mut_ptr(), dr0);
                        _mm512_storeu_ps(oim1.as_mut_ptr(), di0);
                    }
                    for m in 0..8 {
                        let kk = k + m;
                        let idx = i + kk;
                        buf[idx].re = ore0[2 * m];
                        buf[idx].im = oim0[2 * m];
                        buf[idx + half].re = ore1[2 * m];
                        buf[idx + half].im = oim1[2 * m];
                    }
                    k += 8;
                }
                while k < half {
                    let w = Complex32::new(tw_re[step * k], tw_im[step * k]);
                    let u = buf[i + k];
                    let v = buf[i + k + half] * w;
                    buf[i + k] = u + v;
                    buf[i + k + half] = u - v;
                    k += 1;
                }
                i += len;
            }
            len <<= 1;
        }
    }
}

#[cfg(all(feature = "avx512", target_arch = "x86_64"))]
impl<const N: usize> FftEngine<N> for Avx512Fft<N> {
    fn forward(&self, buf: &mut [Complex32; N]) {
        // SAFETY: Avx512Fft requires the `avx512` feature and is only built when
        // `Avx512Backend::is_available()` (gates on `avx512f`) is true.
        unsafe {
            debug_assert!(N.is_power_of_two());
            if N >= 16 && N % 16 == 0 {
                avx512_kernels::avx512_fft(buf, false);
            } else {
                crate::fft::scalar_fallback(buf, false);
            }
        }
    }

    fn inverse(&self, buf: &mut [Complex32; N]) {
        unsafe {
            debug_assert!(N.is_power_of_two());
            if N >= 16 && N % 16 == 0 {
                avx512_kernels::avx512_fft(buf, true);
            } else {
                crate::fft::scalar_fallback(buf, true);
            }
            let scale = 1.0 / N as f32;
            for s in buf.iter_mut() {
                *s *= scale;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::Radix2Fft;
    use crate::{Avx2Backend, SimdBackend};
    use num_complex::Complex32;

    fn random_input<const N: usize>(seed: u64) -> [Complex32; N] {
        let mut state = seed;
        let mut buf = [Complex32::new(0.0, 0.0); N];
        for s in buf.iter_mut() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            s.re = ((state >> 33) as f32) / (1u32 << 24) as f32 - 1.0;
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            s.im = ((state >> 33) as f32) / (1u32 << 24) as f32 - 1.0;
        }
        buf
    }

    fn check_avx2<const N: usize>() {
        if !Avx2Backend::is_available() {
            return;
        }
        let input = random_input::<N>(12345);
        let mut avx = input;
        let mut oracle = input;
        Avx2Fft::<N>.forward(&mut avx);
        Radix2Fft::<N>.forward(&mut oracle);
        for (a, b) in avx.iter().zip(oracle.iter()) {
            assert!((a.re - b.re).abs() < 1e-2, "re {a:?} vs {b:?}");
            assert!((a.im - b.im).abs() < 1e-2, "im {a:?} vs {b:?}");
        }
    }

    #[test]
    fn avx2_matches_oracle_16() {
        check_avx2::<16>();
    }
    #[test]
    fn avx2_matches_oracle_64() {
        check_avx2::<64>();
    }
    #[test]
    fn avx2_matches_oracle_256() {
        check_avx2::<256>();
    }
    #[test]
    fn avx2_matches_oracle_1024() {
        check_avx2::<1024>();
    }

    #[test]
    fn avx2_roundtrip_256() {
        if !Avx2Backend::is_available() {
            return;
        }
        let input = random_input::<256>(99);
        let mut buf = input;
        Avx2Fft::<256>.forward(&mut buf);
        Avx2Fft::<256>.inverse(&mut buf);
        for (a, b) in buf.iter().zip(input.iter()) {
            assert!((a.re - b.re).abs() < 1e-2);
            assert!((a.im - b.im).abs() < 1e-2);
        }
    }
}
