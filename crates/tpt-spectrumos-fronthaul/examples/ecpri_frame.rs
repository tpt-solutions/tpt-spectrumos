//! eCPRI frame build-and-parse example.
//!
//! Demonstrates constructing an eCPRI IQ Data message, serializing it to
//! bytes, and parsing it back.
//!
//! Run with: `cargo run --example ecpri_frame`

use tpt_spectrumos_fronthaul::{EcpriHeader, EcpriMessage, EcpriMessageType};

fn main() {
    // Build an IQ Data message with a synthetic payload.
    let payload: Vec<u8> = (0..32).collect();
    let msg = EcpriMessage::iq_data(payload.clone());

    println!("eCPRI message:");
    println!("  revision:     {}", msg.header.revision);
    println!("  message type: {:?}", msg.header.message_type);
    println!("  payload size: {}", msg.header.payload_size);

    // Serialize to wire bytes.
    let wire = msg.serialize();
    println!("  wire length:  {} bytes", wire.len());
    println!("  wire bytes:   {:02x?}", &wire[..16]);

    // Parse back from wire bytes.
    let parsed = EcpriMessage::parse(&wire).unwrap();
    assert_eq!(parsed.header, msg.header);
    assert_eq!(parsed.payload, payload);
    println!("\nRound-trip: OK — parsed message matches original.");

    // Demonstrate header-only parse.
    let header = EcpriHeader::parse(&wire[..4]).unwrap();
    assert_eq!(header.message_type, EcpriMessageType::IqData);
    println!("Header-only parse: type = {:?}", header.message_type);
}
