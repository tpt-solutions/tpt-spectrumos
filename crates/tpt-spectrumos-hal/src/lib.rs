//! Hardware abstraction / offload backend.
//!
//! `SoftwareOffload` runs the DSP and FEC kernels on the host CPU by delegating
//! to [`tpt_spectrumos_dsp`] and [`tpt_spectrumos_fec`] — a genuine software
//! backend, not a stub. The `fpga` feature module is a documented stub: real
//! FPGA offload would require vendor SDK FFI and DMA buffer management that is
//! out of scope for `v0.1.0` (no hardware available).

use num_complex::Complex32;
use tpt_spectrumos_core::IqSample;
use tpt_spectrumos_dsp::fft::Radix2Fft;
use tpt_spectrumos_dsp::FftEngine;
use tpt_spectrumos_fec::{FecDecoder, FecEncoder, LdpcDecoder, LdpcEncoder};

/// What an offload backend is capable of accelerating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffloadCapabilities {
    /// Whether FFT is offloaded.
    pub fft: bool,
    /// Whether LDPC encode/decode is offloaded.
    pub ldpc: bool,
    /// Whether the backend is a hardware accelerator (FPGA) vs. software.
    pub hardware: bool,
}

/// Software offload backend: runs FFT and LDPC on the host CPU by delegating
/// to the `dsp`/`fec` crates. This is the same code path those crates expose
/// directly, wrapped behind a uniform offload interface.
#[derive(Default)]
pub struct SoftwareOffload {
    encoder: LdpcEncoder,
    decoder: LdpcDecoder,
}

impl SoftwareOffload {
    /// Create a software offload backend.
    pub fn new() -> Self {
        Self {
            encoder: LdpcEncoder::new(),
            decoder: LdpcDecoder::new(),
        }
    }

    /// Report what this backend can accelerate.
    pub fn capabilities(&self) -> OffloadCapabilities {
        OffloadCapabilities {
            fft: true,
            ldpc: true,
            hardware: false,
        }
    }

    /// Offload an FFT of the given size by delegating to the scalar radix-2
    /// engine.
    pub fn fft_offload<const N: usize>(&self, buf: &mut [Complex32; N]) {
        Radix2Fft::<N>.forward(buf);
    }

    /// Offload an inverse FFT of the given size.
    pub fn ifft_offload<const N: usize>(&self, buf: &mut [Complex32; N]) {
        Radix2Fft::<N>.inverse(buf);
    }

    /// Offload LDPC encoding.
    pub fn ldpc_offload_encode(&self, bits: &[u8]) -> Vec<u8> {
        self.encoder.encode(bits)
    }

    /// Offload LDPC decoding (soft LLRs -> bits).
    pub fn ldpc_offload_decode(&self, llrs: &[f32]) -> tpt_spectrumos_core::Result<Vec<u8>> {
        self.decoder.decode(llrs)
    }
}

/// Convenience: offload an I/Q vector through the forward FFT path.
pub fn offload_iq<const N: usize>(samples: &[IqSample; N]) -> [IqSample; N] {
    let mut buf: [Complex32; N] = samples
        .iter()
        .map(|s| Complex32::new(s.i, s.q))
        .collect::<Vec<_>>()
        .try_into()
        .expect("slice len");
    Radix2Fft::<N>.forward(&mut buf);
    buf.iter()
        .map(|c| IqSample::new(c.re, c.im))
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

/// FPGA offload backend (deferred).
///
/// Real FPGA hardware offload would require:
/// - Vendor SDK FFI bindings (e.g. Xilinx/Intel partial-reconfig IP).
/// - DMA buffer management to share I/Q and LLR buffers with the device.
/// - Interrupt/completion handling for asynchronous offload.
///
/// None of this is implementable without target hardware, so this is a
/// documented stub gated behind the `fpga` feature.
#[cfg(feature = "fpga")]
pub mod fpga {
    /// Placeholder FPGA offload handle. Real implementation would own DMA
    /// buffers and a device file descriptor.
    pub struct FpgaOffload {
        /// Phantom marker so the struct is non-empty even as a stub.
        _marker: core::marker::PhantomData<()>,
    }

    impl FpgaOffload {
        /// Construct a (stub) FPGA offload handle. Real code would open the
        /// device and map DMA regions here.
        pub fn new() -> Self {
            Self {
                _marker: core::marker::PhantomData,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_spectrumos_fec::LdpcDecoder as RefDecoder;
    use tpt_spectrumos_fec::LdpcEncoder as RefEncoder;

    #[test]
    fn capabilities_report_software() {
        let hal = SoftwareOffload::new();
        let caps = hal.capabilities();
        assert!(caps.fft && caps.ldpc && !caps.hardware);
    }

    #[test]
    fn fft_matches_reference() {
        let hal = SoftwareOffload::new();
        let mut buf = [Complex32::new(0.0, 0.0); 8];
        for (i, s) in buf.iter_mut().enumerate() {
            *s = Complex32::new(i as f32, (i % 3) as f32);
        }
        let mut ref_buf = buf;
        hal.fft_offload(&mut buf);
        Radix2Fft::<8>.forward(&mut ref_buf);
        for (a, b) in buf.iter().zip(ref_buf.iter()) {
            assert!((a.re - b.re).abs() < 1e-5);
            assert!((a.im - b.im).abs() < 1e-5);
        }
    }

    #[test]
    fn ldpc_matches_reference() {
        let hal = SoftwareOffload::new();
        let ref_enc = RefEncoder::new();
        let ref_dec = RefDecoder::new();
        let info = vec![1u8, 0, 1, 1, 0, 1];
        let cw = hal.ldpc_offload_encode(&info);
        assert_eq!(cw, ref_enc.encode(&info));
        let llrs: Vec<f32> = cw
            .iter()
            .map(|&b| if b == 0 { 5.0 } else { -5.0 })
            .collect();
        assert_eq!(
            hal.ldpc_offload_decode(&llrs).unwrap(),
            ref_dec.decode(&llrs).unwrap()
        );
    }
}
