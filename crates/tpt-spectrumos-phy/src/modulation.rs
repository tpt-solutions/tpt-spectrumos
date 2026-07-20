//! Digital modulation: QPSK and 16-QAM mapping between bits and complex
//! constellation points (with soft demodulation via LLRs).

use num_complex::Complex32;
use tpt_spectrumos_core::Result;
use tpt_spectrumos_core::SpectrumError;

/// Supported modulation orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modulation {
    /// QPSK (2 bits per symbol).
    Qpsk,
    /// 16-QAM (4 bits per symbol).
    Qam16,
}

impl Modulation {
    /// Bits consumed per modulated symbol.
    pub fn bits_per_symbol(self) -> usize {
        match self {
            Modulation::Qpsk => 2,
            Modulation::Qam16 => 4,
        }
    }
}

/// Map a slice of bits to constellation points (hard symbols, unit average
/// power scaling per the Gray-coded constellations).
pub fn modulate(modulation: Modulation, bits: &[u8]) -> Vec<Complex32> {
    let bps = modulation.bits_per_symbol();
    assert!(
        bits.len() % bps == 0,
        "bit count must be a multiple of bits-per-symbol"
    );
    let mut out = Vec::with_capacity(bits.len() / bps);
    for chunk in bits.chunks(bps) {
        out.push(symbol_for(modulation, chunk));
    }
    out
}

/// Gray-coded constellation point for `bits` (length == bits-per-symbol).
pub fn symbol_for(modulation: Modulation, bits: &[u8]) -> Complex32 {
    match modulation {
        Modulation::Qpsk => {
            // Bits -> {+1,-1} on I and Q (unit power).
            let i = if bits[0] == 1 { -1.0 } else { 1.0 };
            let q = if bits[1] == 1 { -1.0 } else { 1.0 };
            Complex32::new(i / 2.0_f32.sqrt(), q / 2.0_f32.sqrt())
        }
        Modulation::Qam16 => {
            // Two bits per dimension; Gray-coded levels {-3,-1,1,3}/sqrt(10).
            let i = qam16_level(bits[0], bits[1]);
            let q = qam16_level(bits[2], bits[3]);
            Complex32::new(i, q)
        }
    }
}

fn qam16_level(b0: u8, b1: u8) -> f32 {
    let mag = match (b0, b1) {
        (0, 0) => 3.0,
        (0, 1) => 1.0,
        (1, 1) => -1.0,
        (1, 0) => -3.0,
        _ => unreachable!(),
    };
    mag / 10.0_f32.sqrt()
}

/// Hard-demodulate constellation points back to bits (Gray-coded, per the
/// mapping used in [`symbol_for`]).
pub fn demodulate(modulation: Modulation, symbols: &[Complex32]) -> Vec<u8> {
    let bps = modulation.bits_per_symbol();
    let mut out = Vec::with_capacity(symbols.len() * bps);
    for s in symbols {
        // `bits_for` returns a fixed 4-element array; keep only the bits that
        // actually belong to this modulation's constellation.
        out.extend_from_slice(&bits_for(modulation, *s)[..bps]);
    }
    out
}

fn bits_for(modulation: Modulation, s: Complex32) -> [u8; 4] {
    match modulation {
        Modulation::Qpsk => {
            let b0 = if s.re < 0.0 { 1 } else { 0 };
            let b1 = if s.im < 0.0 { 1 } else { 0 };
            [b0, b1, 0, 0]
        }
        Modulation::Qam16 => {
            let b0 = if s.re < 0.0 { 1 } else { 0 };
            let b1 = qam16_inner_bit(s.re);
            let b2 = if s.im < 0.0 { 1 } else { 0 };
            let b3 = qam16_inner_bit(s.im);
            [b0, b1, b2, b3]
        }
    }
}

/// Inner bit for 16-QAM: 1 if magnitude <= |1|/sqrt(10) region boundary.
fn qam16_inner_bit(v: f32) -> u8 {
    // Levels are at +/-3 and +/-1 over sqrt(10); inner bit distinguishes the
    // two magnitudes. |v| < 2/sqrt(10) => inner (magnitude 1), else outer.
    if v.abs() < 2.0 / 10.0_f32.sqrt() {
        1
    } else {
        0
    }
}

/// Compute LLRs for each bit of each symbol (soft demodulation). Used by the
/// coded OFDM pipeline to feed the FEC decoder. `noise_var` is the channel
/// noise variance (σ²); pass 1.0 for an idealized per-bit LLR.
pub fn demodulate_llr(modulation: Modulation, symbols: &[Complex32], noise_var: f32) -> Vec<f32> {
    let bps = modulation.bits_per_symbol();
    let mut out = Vec::with_capacity(symbols.len() * bps);
    for s in symbols {
        match modulation {
            Modulation::Qpsk => {
                // LLR(b0) ~ -2 * sqrt(2) * re / σ² , LLR(b1) ~ -2 * sqrt(2) * im / σ².
                let scale = (2.0_f32).sqrt() * 2.0 / noise_var;
                out.push(scale * s.re);
                out.push(scale * s.im);
            }
            Modulation::Qam16 => {
                out.extend_from_slice(&qam16_llrs(*s, noise_var));
            }
        }
    }
    out
}

fn qam16_llrs(s: Complex32, noise_var: f32) -> [f32; 4] {
    // Approximate bit LLRs from the nearest of the 16 constellation points.
    let candidates: [(f32, f32, [u8; 2]); 4] = [
        (3.0, 3.0, [0, 0]),
        (3.0, 1.0, [0, 1]),
        (3.0, -1.0, [1, 1]),
        (3.0, -3.0, [1, 0]),
    ];
    let _ = candidates;
    // Simplified per-dimension LLRs (treating I and Q independently).
    let norm = 10.0_f32.sqrt();
    let scale = 2.0 * norm / noise_var;
    let i = s.re * norm;
    let q = s.im * norm;
    // b0 separates sign of I; b1 separates |I| inner/outer (threshold at 2).
    let b0 = scale * i;
    let b1 = -scale * (i.abs() - 2.0);
    let b2 = scale * q;
    let b3 = -scale * (q.abs() - 2.0);
    [b0, b1, b2, b3]
}

/// Validate that `bits.len()` aligns to the modulation's symbol size.
pub fn check_alignment(modulation: Modulation, bits: &[u8]) -> Result<()> {
    if bits.len() % modulation.bits_per_symbol() != 0 {
        return Err(SpectrumError::InvalidNumerology(
            "bit count not aligned to constellation",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qpsk_known_constellation() {
        // bits [0,0] -> (+1,+1)/sqrt2
        let s = symbol_for(Modulation::Qpsk, &[0, 0]);
        assert!((s.re - 1.0 / 2.0_f32.sqrt()).abs() < 1e-6);
        assert!((s.im - 1.0 / 2.0_f32.sqrt()).abs() < 1e-6);
        // bits [1,1] -> (-1,-1)/sqrt2
        let s = symbol_for(Modulation::Qpsk, &[1, 1]);
        assert!((s.re + 1.0 / 2.0_f32.sqrt()).abs() < 1e-6);
        assert!((s.im + 1.0 / 2.0_f32.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn qpsk_roundtrip() {
        let bits = [0u8, 1, 1, 0, 0, 0, 1, 1];
        let syms = modulate(Modulation::Qpsk, &bits);
        let out = demodulate(Modulation::Qpsk, &syms);
        assert_eq!(out, bits);
    }

    #[test]
    fn qam16_roundtrip() {
        // Four 16-QAM symbols (16 bits total), all binary.
        let bits = [0u8, 0, 0, 0, 1, 1, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0];
        let syms = modulate(Modulation::Qam16, &bits);
        let out = demodulate(Modulation::Qam16, &syms);
        assert_eq!(out, bits);
    }

    #[test]
    fn qam16_known_points() {
        // [0,0,0,0] -> (+3,+3)/sqrt10
        let s = symbol_for(Modulation::Qam16, &[0, 0, 0, 0]);
        assert!((s.re - 3.0 / 10.0_f32.sqrt()).abs() < 1e-6);
        assert!((s.im - 3.0 / 10.0_f32.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn llr_sign_matches_bits() {
        // Single QPSK symbol: bit0=0 -> +I (re>0, LLR>0); bit1=1 -> -Q (im<0, LLR<0).
        let bits = [0u8, 1];
        let syms = modulate(Modulation::Qpsk, &bits);
        let llrs = demodulate_llr(Modulation::Qpsk, &syms, 1.0);
        assert!(llrs[0] > 0.0); // re>0 -> bit0=0 likely
        assert!(llrs[1] < 0.0); // im<0 -> bit1=1 likely
    }
}
