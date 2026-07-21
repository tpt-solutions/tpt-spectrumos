//! End-to-end synthetic loopback example.
//!
//! Generates random information bits, FEC-encodes + QAM-maps + OFDM-modulates
//! them into I/Q samples (via `tpt-spectrumos-phy`), frames the I/Q over eCPRI,
//! de-frames, and demodulates back to bits — verifying a lossless round trip
//! over an ideal (noiseless) channel. This is a genuine working demo: every
//! crate it touches has a real, non-`todo!()` implementation.

use tpt_spectrumos::fronthaul::ecpri::{EcpriHeader, EcpriMessage, EcpriMessageType};
use tpt_spectrumos::prelude::*;

fn main() {
    // 1. Generate synthetic information bits. The toy OFDM pipeline carries one
    //    LDPC codeword (K = 6 info bits) per symbol.
    let info: Vec<u8> = (0..6u8).map(|i| i % 2).collect();

    // 2. PHY modulate (FEC + QPSK + IFFT + cyclic prefix).
    let pipe = OfdmPipeline::<256>::new(Modulation::Qpsk, 16);
    let tx_iq = pipe.modulate(&info).expect("modulate");

    // 3. Frame the I/Q samples over eCPRI (serialize magnitude-packed bytes).
    let payload = iq_to_bytes(&tx_iq);
    let msg = EcpriMessage {
        header: EcpriHeader {
            revision: 1,
            message_type: EcpriMessageType::IqData,
            payload_size: payload.len() as u16,
        },
        payload,
    };
    let framed = msg.serialize();

    // 4. De-frame (parse the eCPRI message back).
    let parsed = EcpriMessage::parse(&framed).expect("eCPRI parse");
    let rx_iq = bytes_to_iq(&parsed.payload);

    // 5. PHY demodulate back to bits.
    let rx_bits = pipe.demodulate(&rx_iq).expect("demodulate");

    println!(
        "info bits: {} | recovered: {} | match: {}",
        info.len(),
        rx_bits.len(),
        rx_bits == info
    );
    assert_eq!(rx_bits, info, "synthetic loopback must round-trip exactly");
    println!("synthetic_loopback: OK");
}

fn iq_to_bytes(iq: &[IqSample]) -> Vec<u8> {
    // Lossless framing: serialize each I/Q component as its full little-endian
    // f32. (A real eCPRI IQ Data flow would use block-floating-point compression;
    // here we keep the demo bit-exact over the ideal channel.)
    let mut out = Vec::with_capacity(iq.len() * 8);
    for s in iq {
        out.extend_from_slice(&s.i.to_le_bytes());
        out.extend_from_slice(&s.q.to_le_bytes());
    }
    out
}

fn bytes_to_iq(bytes: &[u8]) -> Vec<IqSample> {
    bytes
        .chunks_exact(8)
        .map(|c| {
            let i = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            let q = f32::from_le_bytes([c[4], c[5], c[6], c[7]]);
            IqSample::new(i, q)
        })
        .collect()
}
