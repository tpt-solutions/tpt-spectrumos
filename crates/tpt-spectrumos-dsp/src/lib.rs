//! FFT, SIMD backend dispatch, windowing, and channel estimation.
//!
//! ## Unsafe policy
//!
//! This crate is one of three (`dsp`, `hal`, `rt`) permitted to use
//! `unsafe`, per `spec.txt`'s own mitigation strategy: "`unsafe` Rust only
//! in the innermost DSP loops where array bounds are mathematically proven
//! to be safe, wrapped in a safe API." Concretely:
//!
//! - `unsafe` is confined to SIMD intrinsic calls (`core::arch::x86_64`)
//!   inside backend implementations of [`SimdBackend`].
//! - Every `unsafe` block must be preceded by a `// SAFETY:` comment
//!   documenting the invariant that makes it sound (e.g. "guarded by
//!   `is_x86_feature_detected!` above" or "buffer length is `N`, checked by
//!   the caller via a const generic").
//! - Const generics (`FftEngine<const N: usize>`) are used wherever
//!   possible so the compiler can elide bounds checks statically instead of
//!   requiring `unsafe` indexing.
//! - All public APIs built on top of `unsafe` internals must themselves be
//!   safe to call.

pub mod channel_estimation;
pub mod fft;
pub mod window;

#[cfg(target_arch = "x86_64")]
pub mod fft_simd;

use num_complex::Complex32;

/// A fixed-size FFT/IFFT engine over `N` complex samples.
///
/// `N` is a compile-time constant so implementations can size internal
/// twiddle-factor tables and elide bounds checks via const generics.
pub trait FftEngine<const N: usize> {
    /// Compute the forward FFT of `buf` in place.
    fn forward(&self, buf: &mut [Complex32; N]);
    /// Compute the inverse FFT of `buf` in place.
    fn inverse(&self, buf: &mut [Complex32; N]);
}

/// A SIMD backend capable of accelerating DSP kernels on the current CPU.
pub trait SimdBackend {
    /// Human-readable backend name, e.g. `"avx2"` or `"scalar"`.
    fn name(&self) -> &'static str;
    /// Whether this backend's required CPU features are available at
    /// runtime. Must be checked before constructing the backend.
    fn is_available() -> bool
    where
        Self: Sized;
}

/// Portable scalar fallback backend. Always available.
pub struct ScalarBackend;

impl SimdBackend for ScalarBackend {
    fn name(&self) -> &'static str {
        "scalar"
    }

    fn is_available() -> bool {
        true
    }
}

/// AVX2-accelerated backend (x86_64 baseline SIMD target for v0.1).
pub struct Avx2Backend;

impl SimdBackend for Avx2Backend {
    fn name(&self) -> &'static str {
        "avx2"
    }

    fn is_available() -> bool {
        #[cfg(target_arch = "x86_64")]
        {
            is_x86_feature_detected!("avx2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    }
}

/// AVX-512-accelerated backend, opt-in via the `avx512` feature.
#[cfg(feature = "avx512")]
pub struct Avx512Backend;

#[cfg(feature = "avx512")]
impl SimdBackend for Avx512Backend {
    fn name(&self) -> &'static str {
        "avx512"
    }

    fn is_available() -> bool {
        #[cfg(target_arch = "x86_64")]
        {
            is_x86_feature_detected!("avx512f")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    }
}
