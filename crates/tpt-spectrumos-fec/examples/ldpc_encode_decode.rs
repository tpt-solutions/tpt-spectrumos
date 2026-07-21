//! LDPC encode/decode example.
//!
//! Demonstrates encoding a message, adding noise, and decoding the noisy
//! codeword to recover the original bits.
//!
//! Run with: `cargo run --example ldpc_encode_decode`

use tpt_spectrumos_fec::{FecDecoder, FecEncoder, LdpcDecoder, LdpcEncoder};

fn main() {
    let enc = LdpcEncoder::new();
    let dec = LdpcDecoder::new();

    println!(
        "LDPC code: K={} info bits, N={} codeword bits (rate {:.1})",
        enc.info_bits(),
        enc.codeword_bits(),
        enc.info_bits() as f32 / enc.codeword_bits() as f32
    );

    // Encode a known message.
    let info = vec![1u8, 0, 1, 1, 0, 1];
    let cw = enc.encode(&info);
    println!("Info bits:  {info:?}");
    println!("Codeword:   {cw:?}");

    // Convert to soft LLRs (perfect confidence = no noise).
    let llrs_perfect: Vec<f32> = cw
        .iter()
        .map(|&b| if b == 0 { 10.0 } else { -10.0 })
        .collect();
    let decoded = dec.decode(&llrs_perfect).unwrap();
    assert_eq!(decoded, info);
    println!("\nNoiseless decode: OK");

    // Add moderate noise and decode.
    let snr = 2.0f32;
    let mut rng = tpt_spectrumos_testkit::XorShift::new(42);
    let llrs_noisy: Vec<f32> = cw
        .iter()
        .map(|&b| {
            let sym = if b == 0 { 1.0 } else { -1.0 };
            let noisy = sym + rng.next_normal() / snr.sqrt();
            2.0 * snr * noisy
        })
        .collect();
    match dec.decode(&llrs_noisy) {
        Ok(decoded) => {
            let errors: usize = decoded
                .iter()
                .zip(info.iter())
                .filter(|(a, b)| a != b)
                .count();
            println!("Noisy decode (SNR={snr}): recovered with {errors} bit errors");
        }
        Err(e) => {
            println!("Noisy decode (SNR={snr}): uncorrectable — {e}");
        }
    }
}
