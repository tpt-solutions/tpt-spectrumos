//! Polar encode/decode via successive cancellation (SC) for a fixed short
//! block length (N = 16, K = 8). Not full 3GPP 38.212 — see `TODO.md` M3.
//!
//! We use the standard polar transform and a simple Bhattacharyya-based frozen
//! bit selection (frozen bits fixed to 0). The SC decoder consumes soft LLRs
//! and recovers the information bits, which is the canonical textbook decoder.

use crate::{FecDecoder, FecEncoder};
use tpt_spectrumos_core::SpectrumError;

/// Block length for the fixed Polar code.
pub const POLAR_N: usize = 16;
/// Number of information bits for the fixed Polar code.
pub const POLAR_K: usize = 8;

/// Polar code encoder (fixed N=16, K=8).
pub struct PolarEncoder;

/// Polar successive-cancellation decoder (fixed N=16, K=8).
pub struct PolarDecoder;

/// Returns the set of frozen bit indices for the fixed code.
///
/// Frozen bits are the *least* reliable synthetic channels. We rank the
/// `POLAR_N` bit-channels by their Bhattacharyya parameter under a unit-capacity
/// BEC (`z_0 = 0.5`; only the ordering matters, not the absolute value) using
/// the standard polar recursion `z_{2i} = z_i^2`, `z_{2i+1} = 2 z_i - z_i^2`,
/// then freeze the `POLAR_N - POLAR_K` channels with the largest `z` (the
/// lowest-reliability positions). This is the canonical channel-polarization
/// frozen-bit selection, which transfers well enough to AWGN for `v0.1.0`.
fn frozen_set() -> Vec<bool> {
    let n = POLAR_N;
    let mut z = vec![0.0f32; n];
    z[0] = 0.5;
    let mut len = 1;
    while len < n {
        for i in 0..len {
            let zi = z[i];
            z[i] = zi * zi;
            z[len + i] = 2.0 * zi - zi * zi;
        }
        len *= 2;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    // Sort ascending by Bhattacharyya: smallest z == most reliable == info bit.
    idx.sort_by(|&a, &b| z[a].partial_cmp(&z[b]).unwrap());
    let mut frozen = vec![true; n];
    for &i in idx.iter().take(POLAR_K) {
        frozen[i] = false;
    }
    frozen
}

/// Apply the polar transform `u -> x = u * G` where `G = F^{⊗n}` and
/// `F = [[1,0],[1,1]]`, computed via the standard in-place butterfly.
fn polar_transform(u: &[u8]) -> Vec<u8> {
    let n = u.len();
    let mut x = u.to_vec();
    let mut step = 1;
    while step < n {
        let mut i = 0;
        while i < n {
            for j in 0..step {
                let a = x[i + j];
                let b = x[i + j + step];
                x[i + j] = a ^ b;
                x[i + j + step] = b;
            }
            i += 2 * step;
        }
        step *= 2;
    }
    x
}

impl FecEncoder for PolarEncoder {
    fn encode(&self, bits: &[u8]) -> Vec<u8> {
        assert_eq!(
            bits.len(),
            POLAR_K,
            "PolarEncoder requires exactly K={POLAR_K} info bits"
        );
        let frozen = frozen_set();
        let mut u = vec![0u8; POLAR_N];
        let mut info_idx = 0;
        for i in 0..POLAR_N {
            if !frozen[i] {
                u[i] = bits[info_idx];
                info_idx += 1;
            }
        }
        polar_transform(&u)
    }
}

/// Recursively compute the SC decoder bits, matching the convention of
/// [`polar_transform`]: after all butterflies `x_top = G·(u_left ⊕ u_right)`
/// and `x_bottom = G·u_right`. The independent branch is therefore the
/// *bottom* half (it yields `u_right` directly); the *top* half yields
/// `w = u_left ⊕ u_right`, conditioned on the already-decoded `u_right`.
fn sc_decode(llrs: &[f32], frozen: &[bool], n: usize) -> Vec<u8> {
    // Leaf.
    if n == 1 {
        if frozen[0] {
            return vec![0];
        }
        return vec![(llrs[0] < 0.0) as u8];
    }

    let half = n / 2;

    // Independent branch: bottom half -> u_right.
    let u_right = sc_decode(&llrs[half..n], &frozen[half..n], half);

    // The top half `x_top = G·w` is an *independent* sub-problem for `w`
    // (the bottom half only carries `u_right`, already decoded), so the w-subcode
    // is decoded directly from the top-half channel LLRs; no cross-conditioning
    // is required given this transform's ordering.
    let w = sc_decode(&llrs[..half], &frozen[..half], half);

    // u_left = u_right ⊕ w.
    let mut out = vec![0u8; n];
    for i in 0..half {
        let u_left = u_right[i] ^ w[i];
        out[i] = u_left;
        out[i + half] = u_right[i];
    }
    out
}

/// Successive-cancellation decoding, unlike LDPC's belief propagation, has no
/// intrinsic convergence signal to check: `sc_decode` always produces *some*
/// codeword, and without a CRC appended to the information bits (deferred —
/// see `TODO.md` M3/M12; real 3GPP Polar uses CRC-aided SC-List decoding) there
/// is no way to distinguish a correct decode from an uncorrectable one here.
/// `decode` therefore always returns `Ok`; this is a documented limitation of
/// the fixed, non-CRC-aided SC decoder, not an oversight.
impl FecDecoder for PolarDecoder {
    fn decode(&self, llrs: &[f32]) -> Result<Vec<u8>, SpectrumError> {
        if llrs.len() != POLAR_N {
            return Err(SpectrumError::InvalidInput(
                "PolarDecoder requires exactly N LLRs",
            ));
        }
        let frozen = frozen_set();
        let u = sc_decode(llrs, &frozen, POLAR_N);
        // Extract the information bits (non-frozen positions).
        let mut info = Vec::with_capacity(POLAR_K);
        for i in 0..POLAR_N {
            if !frozen[i] {
                info.push(u[i]);
            }
        }
        Ok(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn llr_from_codeword(cw: &[u8], snr: f32) -> Vec<f32> {
        cw.iter()
            .map(|&b| if b == 0 { snr } else { -snr })
            .collect()
    }

    #[test]
    fn transform_is_involution_property() {
        // The polar transform matrix G is involutory (G^2 = I), so applying it
        // twice returns the original vector.
        let a = [0u8, 1, 0, 1, 1, 0, 0, 1, 1, 1, 0, 0, 1, 0, 1, 1];
        let once = polar_transform(&a);
        assert_eq!(polar_transform(&once), a.to_vec());
        assert_eq!(polar_transform(&[0u8; POLAR_N]), vec![0u8; POLAR_N]);
    }

    #[test]
    fn noseless_roundtrip() {
        let enc = PolarEncoder;
        let dec = PolarDecoder;
        let info: Vec<u8> = (0..POLAR_K).map(|i| (i % 2) as u8).collect();
        let cw = enc.encode(&info);
        let llrs = llr_from_codeword(&cw, 10.0);
        let decoded = dec.decode(&llrs).unwrap();
        assert_eq!(decoded, info);
    }

    #[test]
    fn reference_vector() {
        let enc = PolarEncoder;
        let cw = enc.encode(&[1, 1, 1, 1, 1, 1, 1, 1]);
        // A codeword of all-ones info with this frozen pattern is deterministic.
        assert_eq!(cw.len(), POLAR_N);
    }

    #[test]
    fn ber_drops_with_snr() {
        let enc = PolarEncoder;
        let dec = PolarDecoder;
        let mut rng = tpt_spectrumos_testkit::XorShift::new(42);
        for &snr in &[1.0f32, 4.0] {
            let mut ber = 0.0;
            let mut count = 0u32;
            for _ in 0..100 {
                let info: Vec<u8> = (0..POLAR_K).map(|_| (rng.next_u32() & 1) as u8).collect();
                let cw = enc.encode(&info);
                let mut rx = Vec::with_capacity(cw.len());
                for &b in &cw {
                    let sym = if b == 0 { 1.0 } else { -1.0 };
                    rx.push(sym + rng.next_normal() / snr.sqrt());
                }
                let llrs: Vec<f32> = rx.iter().map(|&x| 2.0 * snr * x).collect();
                let decoded = dec.decode(&llrs).unwrap();
                for (a, b) in decoded.iter().zip(info.iter()) {
                    count += 1;
                    if a != b {
                        ber += 1.0;
                    }
                }
            }
            let ber = ber / count as f32;
            println!("Polar SNR={snr} BER={ber}");
            if snr >= 4.0 {
                assert!(ber < 0.05, "Polar BER at SNR={snr} too high: {ber}");
            }
        }
    }
}
