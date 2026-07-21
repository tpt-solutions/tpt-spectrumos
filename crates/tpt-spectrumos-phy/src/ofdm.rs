//! OFDM modulation/demodulation pipeline wiring together FEC (`tpt-spectrumos-fec`),
//! QAM mapping (`modulation`), and the IFFT/FFT (`tpt-spectrumos-dsp`).
//!
//! For `M4` the pipeline operates on a single OFDM symbol of `FFT_SIZE`
//! subcarriers: bits -> FEC-encode -> QAM-map -> IFFT -> cyclic prefix.

use crate::modulation::{demodulate_llr, modulate, Modulation};
use crate::resource_grid::ResourceGrid;
use crate::PhyPipeline;
use tpt_spectrumos_core::IqSample;
use tpt_spectrumos_core::Result;
use tpt_spectrumos_core::SpectrumError;
use tpt_spectrumos_dsp::fft::Radix2Fft;
use tpt_spectrumos_dsp::FftEngine;
use tpt_spectrumos_fec::{FecDecoder, FecEncoder, LdpcDecoder, LdpcEncoder};

/// OFDM modulator/demodulator over a fixed FFT size.
pub struct OfdmPipeline<const FFT_SIZE: usize> {
    modulation: Modulation,
    cyclic_prefix_len: usize,
    noise_var: f32,
    fec_encoder: LdpcEncoder,
    fec_decoder: LdpcDecoder,
}

impl<const FFT_SIZE: usize> OfdmPipeline<FFT_SIZE> {
    /// Build a pipeline with the given modulation and cyclic-prefix length.
    pub fn new(modulation: Modulation, cyclic_prefix_len: usize) -> Self {
        assert!(
            FFT_SIZE.is_power_of_two(),
            "FFT_SIZE must be a power of two"
        );
        Self {
            modulation,
            cyclic_prefix_len,
            noise_var: 1.0,
            fec_encoder: LdpcEncoder::new(),
            fec_decoder: LdpcDecoder::new(),
        }
    }

    /// Set the channel noise variance (σ²) used when computing soft LLRs during
    /// demodulation. Must match the actual AWGN variance for the FEC decoder's
    /// belief propagation to be scaled correctly.
    pub fn with_noise_var(mut self, noise_var: f32) -> Self {
        self.noise_var = noise_var;
        self
    }

    /// Total samples per OFDM symbol (useful + cyclic prefix).
    pub fn symbol_len(&self) -> usize {
        FFT_SIZE + self.cyclic_prefix_len
    }
}

impl<const FFT_SIZE: usize> PhyPipeline for OfdmPipeline<FFT_SIZE> {
    fn modulate(&self, bits: &[u8]) -> Result<Vec<IqSample>> {
        if bits.len() % self.fec_encoder.info_bits() != 0 {
            return Err(SpectrumError::InvalidInput(
                "bit count must be a multiple of the LDPC info-bit size (K)",
            ));
        }
        // 1. FEC-encode.
        let coded = self.fec_encoder.encode(bits);
        // 2. QAM-map (pad to whole symbols).
        let bps = self.modulation.bits_per_symbol();
        let n_syms = coded.len().div_ceil(bps);
        let mut padded = coded.clone();
        padded.resize(n_syms * bps, 0);
        let symbols = modulate(self.modulation, &padded);

        // 3. Map onto subcarriers via the resource grid (DC at index 0; place
        //    data contiguously in the single OFDM symbol and leave the
        //    remainder at its default zero — a single-symbol toy mapping).
        let mut grid = ResourceGrid::<FFT_SIZE, 1>::new();
        for (i, s) in symbols.iter().enumerate().take(FFT_SIZE) {
            grid.write(i, 0, IqSample::new(s.re, s.im));
        }

        // 4. IFFT.
        let mut arr = [num_complex::Complex32::new(0.0, 0.0); FFT_SIZE];
        for (i, cell) in grid.cells().iter().enumerate() {
            arr[i] = num_complex::Complex32::new(cell.i, cell.q);
        }
        Radix2Fft::<FFT_SIZE>.inverse(&mut arr);

        // 5. Cyclic prefix: prepend the last `cyclic_prefix_len` samples.
        let mut out = Vec::with_capacity(self.symbol_len());
        let start = FFT_SIZE - self.cyclic_prefix_len;
        for i in start..FFT_SIZE {
            out.push(IqSample::new(arr[i].re, arr[i].im));
        }
        for i in 0..FFT_SIZE {
            out.push(IqSample::new(arr[i].re, arr[i].im));
        }
        Ok(out)
    }

    fn demodulate(&self, samples: &[IqSample]) -> Result<Vec<u8>> {
        if samples.len() < self.symbol_len() {
            return Err(SpectrumError::InvalidInput(
                "need at least one full OFDM symbol",
            ));
        }
        // Strip cyclic prefix.
        let useful: Vec<num_complex::Complex32> = samples
            [self.cyclic_prefix_len..self.symbol_len()]
            .iter()
            .map(|s| num_complex::Complex32::new(s.i, s.q))
            .collect();
        let mut arr = [num_complex::Complex32::new(0.0, 0.0); FFT_SIZE];
        arr.copy_from_slice(&useful);

        // FFT.
        Radix2Fft::<FFT_SIZE>.forward(&mut arr);

        // Read the post-FFT per-subcarrier samples back through the resource
        // grid (the receive-side mirror of the write in `modulate`).
        let mut grid = ResourceGrid::<FFT_SIZE, 1>::new();
        for (i, c) in arr.iter().enumerate() {
            grid.write(i, 0, IqSample::new(c.re, c.im));
        }
        let rx_symbols: Vec<num_complex::Complex32> = grid
            .cells()
            .iter()
            .map(|c| num_complex::Complex32::new(c.i, c.q))
            .collect();

        // QAM demodulate to LLRs, then FEC decode.
        // The forward FFT is non-unitary (no 1/N scaling), so frequency-domain
        // AWGN variance is `FFT_SIZE` times the time-domain variance supplied to
        // the pipeline. Scale the noise variance accordingly for correct LLRs.
        let llrs: Vec<f32> = demodulate_llr(
            self.modulation,
            &rx_symbols,
            self.noise_var * FFT_SIZE as f32,
        );
        // Only the first `coded_symbols * bps` LLRs are meaningful — the
        // remaining subcarriers carry no data and produce garbage LLRs that
        // would cause the FEC decoder to fail. Compute the number of coded
        // symbols from the FEC and modulation parameters.
        let n = self.fec_encoder.codeword_bits();
        let bps = self.modulation.bits_per_symbol();
        let coded_symbols = n / bps;
        let llrs_len = coded_symbols * bps;
        let decoded = self.fec_decoder.decode(&llrs[..llrs_len])?;
        Ok(decoded[..self.fec_encoder.info_bits()].to_vec())
    }
}

impl<const FFT_SIZE: usize> OfdmPipeline<FFT_SIZE> {
    /// Modulate without FEC (raw QAM -> IFFT) — useful for testing the
    /// uncoded path. Returns the full OFDM symbol including cyclic prefix.
    pub fn modulate_uncoded(&self, bits: &[u8]) -> Result<Vec<IqSample>> {
        crate::modulation::check_alignment(self.modulation, bits)?;
        let symbols = modulate(self.modulation, bits);
        let mut buf = vec![num_complex::Complex32::new(0.0, 0.0); FFT_SIZE];
        for (i, s) in symbols.iter().enumerate().take(FFT_SIZE) {
            buf[i] = *s;
        }
        let mut arr = [num_complex::Complex32::new(0.0, 0.0); FFT_SIZE];
        arr.copy_from_slice(&buf);
        Radix2Fft::<FFT_SIZE>.inverse(&mut arr);
        let mut out = Vec::with_capacity(self.symbol_len());
        let start = FFT_SIZE - self.cyclic_prefix_len;
        for i in start..FFT_SIZE {
            out.push(IqSample::new(arr[i].re, arr[i].im));
        }
        for i in 0..FFT_SIZE {
            out.push(IqSample::new(arr[i].re, arr[i].im));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modulation::demodulate;

    #[test]
    fn uncoded_roundtrip() {
        let pipe = OfdmPipeline::<16>::new(Modulation::Qpsk, 4);
        let bits = [0u8, 1, 1, 0, 0, 0, 1, 1];
        let sym = pipe.modulate_uncoded(&bits).unwrap();
        // Demodulate uncoded: just recompute symbols from the FFT.
        let useful: Vec<num_complex::Complex32> = sym[pipe.cyclic_prefix_len..pipe.symbol_len()]
            .iter()
            .map(|s| num_complex::Complex32::new(s.i, s.q))
            .collect();
        let mut arr = [num_complex::Complex32::new(0.0, 0.0); 16];
        arr.copy_from_slice(&useful);
        Radix2Fft::<16>.forward(&mut arr);
        let out = demodulate(Modulation::Qpsk, &arr[..bits.len() / 2]);
        assert_eq!(out, bits);
    }

    #[test]
    fn coded_roundtrip_noiseless() {
        let pipe = OfdmPipeline::<256>::new(Modulation::Qpsk, 16);
        // LDPC K == 6, so feed a multiple of 6 info bits.
        let info: Vec<u8> = vec![1, 0, 1, 1, 0, 1];
        let tx = pipe.modulate(&info).unwrap();
        let rx = pipe.demodulate(&tx).unwrap();
        assert_eq!(rx, info);
    }

    #[test]
    fn modulate_rejects_misaligned_bits() {
        let pipe = OfdmPipeline::<256>::new(Modulation::Qpsk, 16);
        // LDPC K == 6; 5 bits is not a multiple of K.
        let info: Vec<u8> = vec![1, 0, 1, 1, 0];
        assert!(pipe.modulate(&info).is_err());
    }

    #[test]
    fn demodulate_rejects_short_input() {
        let pipe = OfdmPipeline::<256>::new(Modulation::Qpsk, 16);
        let too_short = vec![IqSample::new(0.0, 0.0); pipe.symbol_len() - 1];
        assert!(pipe.demodulate(&too_short).is_err());
    }

    #[test]
    fn coded_with_awgn() {
        // Light AWGN within FEC correction capability: over many realizations
        // the LDPC decoder should recover the information bits with a very low
        // bit-error rate. A single realization is not guaranteed error-free, so
        // this is a BER regression guard rather than an exact round-trip.
        let noise_sigma = 0.01f32;
        let pipe = OfdmPipeline::<256>::new(Modulation::Qpsk, 16)
            .with_noise_var(noise_sigma * noise_sigma);
        let info: Vec<u8> = vec![1, 0, 1, 1, 0, 1];
        let mut total = 0;
        let mut errors = 0;
        for seed in 0..200u64 {
            let mut tx = pipe.modulate(&info).unwrap();
            let mut rng = tpt_spectrumos_testkit::XorShift::new(seed);
            for s in tx.iter_mut() {
                s.i += rng.next_normal() * noise_sigma;
                s.q += rng.next_normal() * noise_sigma;
            }
            // Decode failure (uncorrectable codeword) counts as every info bit
            // wrong — a conservative worst-case BER contribution.
            match pipe.demodulate(&tx) {
                Ok(rx) => {
                    for (a, b) in rx.iter().zip(info.iter()) {
                        total += 1;
                        if a != b {
                            errors += 1;
                        }
                    }
                }
                Err(_) => {
                    total += info.len();
                    errors += info.len();
                }
            }
        }
        let ber = errors as f32 / total as f32;
        assert!(ber < 0.02, "AWGN BER too high: {ber}");
    }
}
