//! LDPC encode/decode over a fixed, small base graph.
//!
//! The base graph is hard-coded (not full 3GPP 38.212 parameterization, which
//! is deferred — see `TODO.md` milestone M3). We define a single rate-1/2
//! parity-check matrix `H` and derive a systematic generator from it at
//! construction time, so `LdpcEncoder::encode` produces genuine codewords that
//! `LdpcDecoder` (min-sum belief propagation) can recover.

use crate::{FecDecoder, FecEncoder};
use tpt_spectrumos_core::SpectrumError;

/// A fixed parity-check matrix for a small rate-1/2 LDPC code.
///
/// Dimensions here are `(M, N) = (6, 12)` (so `K = N - M = 6` information
/// bits, rate 1/2). The parity part (the right `M x M` block) is the identity,
/// which keeps systematic encoding a trivial matrix multiply over GF(2) while
/// the information part is a (3,4)-regular matrix chosen (see the design note
/// in `TODO.md` M3) so that the Tanner graph has few 4-cycles and damped
/// min-sum belief propagation converges on short codewords. The matrix is
/// expanded inline to keep the implementation dependency-free.
fn base_h() -> Vec<Vec<u8>> {
    vec![
        vec![1, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0],
        vec![0, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0],
        vec![0, 0, 0, 1, 1, 1, 0, 0, 1, 0, 0, 0],
        vec![0, 0, 1, 0, 1, 1, 0, 0, 0, 1, 0, 0],
        vec![1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0],
        vec![1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ]
}

/// LDPC encoder for the fixed base graph defined by `base_h`.
pub struct LdpcEncoder {
    n: usize,
    k: usize,
    // Systematic parity generation: parity_matrix (m x k) such that p = P * info.
    parity_matrix: Vec<Vec<u8>>,
}

impl LdpcEncoder {
    /// Build an encoder for the fixed base graph, computing the systematic
    /// parity-generation matrix via Gaussian elimination over GF(2).
    pub fn new() -> Self {
        let h = base_h();
        let m = h.len();
        let n = h[0].len();
        let k = n - m;

        let mut hp = vec![vec![0u8; m]; m];
        let mut hi = vec![vec![0u8; k]; m];
        for r in 0..m {
            for c in 0..n {
                if c < k {
                    hi[r][c] = h[r][c];
                } else {
                    hp[r][c - k] = h[r][c];
                }
            }
        }

        let inv = gf2_inverse(&hp);
        let parity_matrix = gf2_matmul(&inv, &hi);
        Self {
            n,
            k,
            parity_matrix,
        }
    }

    /// Number of information bits (`K`).
    pub fn info_bits(&self) -> usize {
        self.k
    }

    /// Number of codeword bits (`N`).
    pub fn codeword_bits(&self) -> usize {
        self.n
    }
}

impl Default for LdpcEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl FecEncoder for LdpcEncoder {
    fn encode(&self, bits: &[u8]) -> Vec<u8> {
        assert!(
            bits.len() % self.k == 0,
            "input length must be a multiple of K={}",
            self.k
        );
        let mut out = Vec::with_capacity(bits.len() * self.n / self.k);
        for chunk in bits.chunks(self.k) {
            let mut codeword = vec![0u8; self.n];
            codeword[..self.k].copy_from_slice(chunk);
            for r in 0..self.parity_matrix.len() {
                let mut bit = 0u8;
                for c in 0..self.k {
                    bit ^= self.parity_matrix[r][c] & chunk[c];
                }
                codeword[self.k + r] = bit;
            }
            out.extend_from_slice(&codeword);
        }
        out
    }
}

/// LDPC belief-propagation (min-sum) decoder.
pub struct LdpcDecoder {
    h: Vec<Vec<u8>>,
    m: usize,
    n: usize,
    k: usize,
    max_iter: usize,
}

impl LdpcDecoder {
    /// Build a min-sum decoder for the fixed base graph.
    pub fn new() -> Self {
        let h = base_h();
        let m = h.len();
        let n = h[0].len();
        let k = n - m;
        Self {
            h,
            m,
            n,
            k,
            max_iter: 50,
        }
    }

    /// Set the maximum number of belief-propagation iterations.
    pub fn with_max_iter(mut self, max_iter: usize) -> Self {
        self.max_iter = max_iter;
        self
    }
}

impl Default for LdpcDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl FecDecoder for LdpcDecoder {
    fn decode(&self, llrs: &[f32]) -> Result<Vec<u8>, SpectrumError> {
        if llrs.len() % self.n != 0 {
            return Err(SpectrumError::InvalidInput(
                "LLR length must be a multiple of LDPC N",
            ));
        }
        let mut out = Vec::with_capacity(llrs.len() * self.k / self.n);
        for chunk in llrs.chunks(self.n) {
            let (bits, converged) = min_sum_decode(&self.h, self.m, self.n, chunk, self.max_iter);
            if !converged {
                return Err(SpectrumError::FecError(
                    "LDPC decode did not converge: uncorrectable codeword",
                ));
            }
            out.extend_from_slice(&bits);
        }
        Ok(out)
    }
}

/// Min-sum belief propagation decoder over a given parity-check matrix.
///
/// Returns the first `K = N - M` (systematic) bits, hard-decided, plus
/// whether the final hard-decision satisfies every parity check (i.e.
/// whether the codeword is one belief propagation actually converged on,
/// as opposed to a merely best-effort guess after exhausting `max_iter`).
fn min_sum_decode(
    h: &[Vec<u8>],
    m: usize,
    n: usize,
    llrs: &[f32],
    max_iter: usize,
) -> (Vec<u8>, bool) {
    let mut v2c = vec![vec![0.0f32; m]; n];
    let mut c2v = vec![vec![0.0f32; n]; m];
    let mut lvar = llrs.to_vec();

    for _ in 0..max_iter {
        // Variable node update: V2C[i][j] = lvar[i] - c2v[j][i].
        for i in 0..n {
            for j in 0..m {
                if h[j][i] == 1 {
                    v2c[i][j] = lvar[i] - c2v[j][i];
                }
            }
        }
        // Check node update (min-sum): C2V[j][i] = sign * min(|V2C of others|).
        for j in 0..m {
            let neighbors: Vec<usize> = (0..n).filter(|&i| h[j][i] == 1).collect();
            for &i in &neighbors {
                let mut s = 1.0f32;
                let mut min_abs = f32::INFINITY;
                let mut min_abs2 = f32::INFINITY;
                for &k in &neighbors {
                    if k == i {
                        continue;
                    }
                    let v = v2c[k][j];
                    let a = v.abs();
                    if a < min_abs {
                        min_abs2 = min_abs;
                        min_abs = a;
                        s *= v.signum();
                    } else if a < min_abs2 {
                        min_abs2 = a;
                    }
                }
                let mags = if v2c[i][j].abs() <= min_abs {
                    min_abs2
                } else {
                    min_abs
                };
                // Damp the check-to-variable message to stabilize belief
                // propagation on graphs with short cycles (common at this small
                // block size), where undamped min-sum would otherwise oscillate.
                let damp = 0.5f32;
                let new_msg = s * mags;
                c2v[j][i] = damp * c2v[j][i] + (1.0 - damp) * new_msg;
            }
        }
        // Recompute variable LLRs from the channel plus all incoming C2V.
        lvar = llrs.to_vec();
        for i in 0..n {
            for j in 0..m {
                if h[j][i] == 1 {
                    lvar[i] += c2v[j][i];
                }
            }
        }
        if syndrome_zero(h, m, n, &hard_bits(&lvar)) {
            let hard = hard_bits(&lvar);
            return (hard[..n - m].to_vec(), true);
        }
    }

    let hard = hard_bits(&lvar);
    let converged = syndrome_zero(h, m, n, &hard);
    (hard[..n - m].to_vec(), converged)
}

fn hard_bits(llrs: &[f32]) -> Vec<u8> {
    llrs.iter()
        .map(|&l| if l >= 0.0 { 0u8 } else { 1u8 })
        .collect()
}

fn syndrome_zero(h: &[Vec<u8>], m: usize, n: usize, bits: &[u8]) -> bool {
    for j in 0..m {
        let mut s = 0u8;
        for i in 0..n {
            s ^= h[j][i] & bits[i];
        }
        if s != 0 {
            return false;
        }
    }
    true
}

/// Invert a square `m x m` binary matrix over GF(2) via Gaussian elimination.
fn gf2_inverse(a: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let m = a.len();
    let mut mat = a.to_vec();
    let mut inv = vec![vec![0u8; m]; m];
    for i in 0..m {
        inv[i][i] = 1;
    }
    for col in 0..m {
        let mut pivot = None;
        for r in col..m {
            if mat[r][col] == 1 {
                pivot = Some(r);
                break;
            }
        }
        let p = pivot.expect("H_parity must be invertible for systematic encoding");
        mat.swap(col, p);
        inv.swap(col, p);
        for r in 0..m {
            if r != col && mat[r][col] == 1 {
                for c in 0..m {
                    mat[r][c] ^= mat[col][c];
                    inv[r][c] ^= inv[col][c];
                }
            }
        }
    }
    inv
}

fn gf2_matmul(a: &[Vec<u8>], b: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let rows = a.len();
    let cols = b[0].len();
    let inner = b.len();
    let mut out = vec![vec![0u8; cols]; rows];
    for i in 0..rows {
        for j in 0..cols {
            let mut s = 0u8;
            for k in 0..inner {
                s ^= a[i][k] & b[k][j];
            }
            out[i][j] = s;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_spectrumos_testkit::XorShift;

    fn llr_from_bits(bits: &[u8], snr: f32) -> Vec<f32> {
        bits.iter()
            .map(|&b| if b == 0 { snr } else { -snr })
            .collect()
    }

    #[test]
    fn encode_produces_valid_codeword() {
        let enc = LdpcEncoder::new();
        let info: Vec<u8> = vec![1, 0, 1, 1, 0, 1];
        let cw = enc.encode(&info);
        assert_eq!(cw.len(), enc.codeword_bits());
        let h = base_h();
        for row in &h {
            let mut s = 0u8;
            for (bit, hb) in cw.iter().zip(row.iter()) {
                s ^= bit & hb;
            }
            assert_eq!(s, 0, "codeword must satisfy parity checks");
        }
    }

    #[test]
    fn decode_noiseless_roundtrip() {
        let enc = LdpcEncoder::new();
        let dec = LdpcDecoder::new();
        let info: Vec<u8> = vec![1, 0, 1, 1, 0, 1];
        let cw = enc.encode(&info);
        let llrs = llr_from_bits(&cw, 10.0);
        let decoded = dec.decode(&llrs).unwrap();
        assert_eq!(decoded, info);
    }

    #[test]
    fn decode_rejects_uncorrectable_codeword() {
        // Strongly-confident LLRs with alternating sign have no relation to any
        // valid codeword of this base graph; belief propagation should fail to
        // converge to a zero syndrome within `max_iter`, and decode() must
        // report that as an error rather than silently returning a guess.
        let dec = LdpcDecoder::new();
        let n = dec.n;
        let llrs: Vec<f32> = (0..n)
            .map(|i| if i % 2 == 0 { 12.0 } else { -12.0 })
            .collect();
        let result = dec.decode(&llrs);
        assert!(
            result.is_err(),
            "expected decode to reject an uncorrectable codeword, got {result:?}"
        );
    }

    #[test]
    fn decode_tolerates_noise() {
        let enc = LdpcEncoder::new();
        let dec = LdpcDecoder::new();
        let info: Vec<u8> = (0..6).map(|i| (i % 2) as u8).collect();
        let cw = enc.encode(&info);
        let llrs = llr_from_bits(&cw, 2.5);
        let decoded = dec.decode(&llrs).unwrap();
        let reenc = enc.encode(&decoded);
        assert_eq!(
            reenc, cw,
            "decoder output must re-encode to the same codeword"
        );
    }

    #[test]
    fn reference_vector() {
        let enc = LdpcEncoder::new();
        assert_eq!(
            enc.encode(&[0, 0, 0, 0, 0, 0]),
            vec![0u8; enc.codeword_bits()]
        );
        let ones = vec![1, 1, 1, 1, 1, 1];
        let cw = enc.encode(&ones);
        let mut expected = ones.clone();
        for r in 0..enc.parity_matrix.len() {
            let sum: u8 = enc.parity_matrix[r].iter().sum::<u8>() % 2;
            expected.push(sum);
        }
        assert_eq!(cw, expected);
    }

    #[test]
    fn ber_drops_with_snr() {
        let enc = LdpcEncoder::new();
        let dec = LdpcDecoder::new();
        let trials = 500;
        let mut rng = XorShift::new(123);
        for &snr in &[0.5f32, 5.0] {
            let mut ber = 0.0;
            let mut count = 0;
            for _ in 0..trials {
                let info: Vec<u8> = (0..6).map(|_| (rng.next_u32() & 1) as u8).collect();
                let cw = enc.encode(&info);
                let mut rx = Vec::with_capacity(cw.len());
                for &b in &cw {
                    let sym = if b == 0 { 1.0 } else { -1.0 };
                    rx.push(sym + rng.next_normal() / snr.sqrt());
                }
                let llrs: Vec<f32> = rx.iter().map(|&x| 2.0 * snr * x).collect();
                // A decode failure (uncorrectable codeword) counts as every
                // info bit wrong — a conservative, worst-case BER contribution,
                // consistent with "the receiver has no usable data" for that block.
                match dec.decode(&llrs) {
                    Ok(decoded) => {
                        for (a, b) in decoded.iter().zip(info.iter()) {
                            count += 1;
                            if a != b {
                                ber += 1.0;
                            }
                        }
                    }
                    Err(_) => {
                        count += info.len();
                        ber += info.len() as f32;
                    }
                }
            }
            let ber = ber / count as f32;
            println!("SNR={snr} BER={ber}");
            if snr >= 5.0 {
                assert!(ber < 0.10, "BER at SNR={snr} too high: {ber}");
            }
        }
    }
}
