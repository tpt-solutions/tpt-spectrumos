//! eCPRI 1.2 common header + IQ Data message type.
//!
//! Layout (per eCPRI 1.2 specification, section 3.2):
//! ```text
//! 0                   1                   2                   3
//! 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
//! +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
//! |Rsv|  Ver  |  Msg Type |          Payload Size (2 octets)      |
//! +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
//! ```
//! `Rsv` is the 4-bit reserved/pad field; `Ver` is the 3-bit protocol
//! revision; `Msg Type` is the 1-byte message type.

use tpt_spectrumos_core::SpectrumError;

/// eCPRI message types we support (subset of the 1.2 enumeration).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EcpriMessageType {
    /// IQ Data (type 0).
    IqData,
    /// Real-Time Control Data (type 3).
    RtcData,
    /// Remote Memory Access (type 4).
    RemoteMemoryAccess,
    /// Event Indication (type 5).
    EventIndication,
    /// One-way Delay Measurement (type 6).
    OneWayDelayMeasurement,
    /// Remote Reset (type 7).
    RemoteReset,
    /// Vendor-specific (type 255).
    VendorSpecific,
    /// Any other message type not explicitly modeled here.
    Other(u8),
}

impl EcpriMessageType {
    /// Encode as the on-wire `u8`.
    pub fn to_u8(self) -> u8 {
        match self {
            EcpriMessageType::IqData => 0,
            EcpriMessageType::RtcData => 3,
            EcpriMessageType::RemoteMemoryAccess => 4,
            EcpriMessageType::EventIndication => 5,
            EcpriMessageType::OneWayDelayMeasurement => 6,
            EcpriMessageType::RemoteReset => 7,
            EcpriMessageType::VendorSpecific => 255,
            EcpriMessageType::Other(v) => v,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => EcpriMessageType::IqData,
            3 => EcpriMessageType::RtcData,
            4 => EcpriMessageType::RemoteMemoryAccess,
            5 => EcpriMessageType::EventIndication,
            6 => EcpriMessageType::OneWayDelayMeasurement,
            7 => EcpriMessageType::RemoteReset,
            255 => EcpriMessageType::VendorSpecific,
            other => EcpriMessageType::Other(other),
        }
    }
}

/// The fixed 4-byte eCPRI common header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EcpriHeader {
    /// Protocol revision (3 bits, 0..=7).
    pub revision: u8,
    /// Message type.
    pub message_type: EcpriMessageType,
    /// Payload size in bytes (number of octets following the common header).
    pub payload_size: u16,
}

impl EcpriHeader {
    /// Size of the common header in bytes.
    pub const LENGTH: usize = 4;

    /// Serialize the common header to a 4-byte buffer.
    pub fn serialize(&self) -> [u8; 4] {
        let mut buf = [0u8; 4];
        // byte0: [4 bits rsv][3 bits ver][1 bit high of msg type]
        let ver = self.revision & 0b111;
        let mt = self.message_type.to_u8();
        buf[0] = (ver << 1) | (mt >> 7);
        buf[1] = mt & 0x7F;
        buf[2] = (self.payload_size >> 8) as u8;
        buf[3] = (self.payload_size & 0xFF) as u8;
        buf
    }

    /// Parse the common header from exactly 4 bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, SpectrumError> {
        if bytes.len() < 4 {
            return Err(SpectrumError::FronthaulError("eCPRI header truncated"));
        }
        let ver = (bytes[0] >> 1) & 0b111;
        let mt = ((bytes[0] & 0x01) << 7) | (bytes[1] & 0x7F);
        let payload_size = u16::from_be_bytes([bytes[2], bytes[3]]);
        Ok(Self {
            revision: ver,
            message_type: EcpriMessageType::from_u8(mt),
            payload_size,
        })
    }
}

/// An eCPRI message: common header plus its payload. For now payloads are kept
/// as raw bytes; we model the IQ Data message structure on top via helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EcpriMessage {
    /// Common header.
    pub header: EcpriHeader,
    /// Raw payload bytes (length == `header.payload_size` for well-formed msgs).
    pub payload: Vec<u8>,
}

impl EcpriMessage {
    /// Build an IQ Data message with the given payload.
    ///
    /// # Panics
    /// Panics if `payload.len()` exceeds `u16::MAX` (the eCPRI header can
    /// only represent payload sizes up to 65535 bytes).
    pub fn iq_data(payload: Vec<u8>) -> Self {
        assert!(
            payload.len() <= u16::MAX as usize,
            "eCPRI payload too large for u16 payload_size field ({} > {})",
            payload.len(),
            u16::MAX
        );
        let header = EcpriHeader {
            revision: 1,
            message_type: EcpriMessageType::IqData,
            payload_size: payload.len() as u16,
        };
        Self { header, payload }
    }

    /// Serialize the full message (header + payload).
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + self.payload.len());
        out.extend_from_slice(&self.header.serialize());
        out.extend_from_slice(&self.payload);
        out
    }

    /// Parse a full message from bytes. Validates that the buffer is exactly
    /// `4 + payload_size` bytes, and rejects truncated input.
    pub fn parse(bytes: &[u8]) -> Result<Self, SpectrumError> {
        if bytes.len() < 4 {
            return Err(SpectrumError::FronthaulError("eCPRI message too short"));
        }
        let header = EcpriHeader::parse(bytes)?;
        let expected = 4 + header.payload_size as usize;
        if bytes.len() != expected {
            return Err(SpectrumError::FronthaulError(
                "eCPRI payload length mismatch",
            ));
        }
        let payload = bytes[4..expected].to_vec();
        Ok(Self { header, payload })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn header_roundtrip() {
        let h = EcpriHeader {
            revision: 1,
            message_type: EcpriMessageType::IqData,
            payload_size: 1000,
        };
        let buf = h.serialize();
        let parsed = EcpriHeader::parse(&buf).unwrap();
        assert_eq!(parsed, h);
    }

    #[test]
    fn header_known_good() {
        // revision=1, msg type=0 (IQ Data) -> byte0 = 0b000_0001?1 = 0x02, byte1=0.
        let buf = [0x02, 0x00, 0x03, 0xE8];
        let h = EcpriHeader::parse(&buf).unwrap();
        assert_eq!(h.revision, 1);
        assert_eq!(h.message_type, EcpriMessageType::IqData);
        assert_eq!(h.payload_size, 1000);
    }

    #[test]
    fn message_roundtrip() {
        let msg = EcpriMessage::iq_data(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        let bytes = msg.serialize();
        let parsed = EcpriMessage::parse(&bytes).unwrap();
        assert_eq!(parsed, msg);
    }

    #[test]
    fn truncated_rejected() {
        // Header claims 10-byte payload but only 2 follow.
        let bytes = [0x02, 0x00, 0x00, 0x0A, 0xFF, 0xFF];
        assert!(EcpriMessage::parse(&bytes).is_err());
    }

    #[test]
    fn garbage_rejected() {
        assert!(EcpriHeader::parse(&[0u8; 2]).is_err());
        assert!(EcpriMessage::parse(&[]).is_err());
    }

    #[test]
    fn other_message_type_roundtrip() {
        let h = EcpriHeader {
            revision: 0,
            message_type: EcpriMessageType::Other(42),
            payload_size: 4,
        };
        assert_eq!(EcpriHeader::parse(&h.serialize()).unwrap(), h);
    }

    proptest::proptest! {
        #[test]
        fn prop_header_roundtrip(rev in 0u8..8, mt in any::<u8>(), size in 0u16..4000) {
            let h = EcpriHeader {
                revision: rev,
                message_type: EcpriMessageType::from_u8(mt),
                payload_size: size,
            };
            prop_assert_eq!(EcpriHeader::parse(&h.serialize()).unwrap(), h);
        }

        #[test]
        fn prop_message_roundtrip(rev in 0u8..8, payload in proptest::collection::vec(any::<u8>(), 0..400)) {
            let msg = EcpriMessage {
                header: EcpriHeader {
                    revision: rev,
                    message_type: EcpriMessageType::IqData,
                    payload_size: payload.len() as u16,
                },
                payload,
            };
            prop_assert_eq!(EcpriMessage::parse(&msg.serialize()).unwrap(), msg);
        }
    }
}
