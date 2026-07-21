//! IEEE 1914.3 Radio over Ethernet (RoE) packet header (subset).
//!
//! RoE wraps fronthaul payloads in an Ethernet frame with a RoE encapsulation
//! header. We model the common RoE header + a Data/Reset message type and
//! provide total parse/serialize with the same `Result`-only contract as eCPRI.

use tpt_spectrumos_core::SpectrumError;

/// RoE message / encapsulation types we model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoeType {
    /// RoE Data (structure-agnostic payload mapping).
    Data,
    /// Control / Reset message.
    Control,
    /// Any other (vendor) type.
    Other(u8),
}

impl RoeType {
    fn to_u8(self) -> u8 {
        match self {
            RoeType::Data => 0,
            RoeType::Control => 1,
            RoeType::Other(v) => v,
        }
    }
    fn from_u8(v: u8) -> Self {
        match v {
            0 => RoeType::Data,
            1 => RoeType::Control,
            other => RoeType::Other(other),
        }
    }
}

/// RoE common header (8 bytes): 2-byte ethertype-ish start is handled by the
/// caller's Ethernet frame; here we model the RoE encapsulation header itself.
///
/// ```text
/// 0                   1                   2                   3
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// | Ver |  Type   |   Reserved    |        PC (payload count)     |
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// |                       Flow ID (4 bytes)                       |
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoeHeader {
    /// RoE version (4 bits).
    pub version: u8,
    /// Encapsulation type.
    pub roe_type: RoeType,
    /// Payload count (e.g. number of IQ samples), 2 bytes.
    pub payload_count: u16,
    /// Flow identifier (4 bytes).
    pub flow_id: u32,
}

impl RoeHeader {
    /// Fixed header length in bytes.
    pub const LENGTH: usize = 8;

    /// Serialize to 8 bytes.
    pub fn serialize(&self) -> [u8; 8] {
        let mut buf = [0u8; 8];
        buf[0] = ((self.version & 0x0F) << 4) | (self.roe_type.to_u8() & 0x0F);
        buf[2] = (self.payload_count >> 8) as u8;
        buf[3] = (self.payload_count & 0xFF) as u8;
        buf[4..8].copy_from_slice(&self.flow_id.to_be_bytes());
        buf
    }

    /// Parse from exactly 8 bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, SpectrumError> {
        if bytes.len() < 8 {
            return Err(SpectrumError::FronthaulError("RoE header truncated"));
        }
        let version = (bytes[0] >> 4) & 0x0F;
        let roe_type = RoeType::from_u8(bytes[0] & 0x0F);
        let payload_count = u16::from_be_bytes([bytes[2], bytes[3]]);
        let flow_id = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        Ok(Self {
            version,
            roe_type,
            payload_count,
            flow_id,
        })
    }
}

/// A full RoE message (header + payload).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoeMessage {
    /// RoE header.
    pub header: RoeHeader,
    /// Payload bytes.
    pub payload: Vec<u8>,
}

impl RoeMessage {
    /// Build a Data message.
    ///
    /// # Panics
    /// Panics if `payload.len()` exceeds `u16::MAX` (the RoE header can
    /// only represent payload counts up to 65535 bytes).
    pub fn data(flow_id: u32, payload: Vec<u8>) -> Self {
        assert!(
            payload.len() <= u16::MAX as usize,
            "RoE payload too large for u16 payload_count field ({} > {})",
            payload.len(),
            u16::MAX
        );
        let header = RoeHeader {
            version: 1,
            roe_type: RoeType::Data,
            payload_count: payload.len() as u16,
            flow_id,
        };
        Self { header, payload }
    }

    /// Serialize (header + payload).
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.payload.len());
        out.extend_from_slice(&self.header.serialize());
        out.extend_from_slice(&self.payload);
        out
    }

    /// Parse a full message; validates exact length — rejects both truncated
    /// and over-long buffers (aligned with `EcpriMessage::parse`'s strictness).
    pub fn parse(bytes: &[u8]) -> Result<Self, SpectrumError> {
        if bytes.len() < 8 {
            return Err(SpectrumError::FronthaulError("RoE message too short"));
        }
        let header = RoeHeader::parse(bytes)?;
        let expected = 8 + header.payload_count as usize;
        if bytes.len() != expected {
            return Err(SpectrumError::FronthaulError("RoE payload length mismatch"));
        }
        let payload = bytes[8..expected].to_vec();
        Ok(Self { header, payload })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn roe_header_roundtrip() {
        let h = RoeHeader {
            version: 1,
            roe_type: RoeType::Data,
            payload_count: 512,
            flow_id: 0xDEAD_BEEF,
        };
        assert_eq!(RoeHeader::parse(&h.serialize()).unwrap(), h);
    }

    #[test]
    fn roe_message_roundtrip() {
        let msg = RoeMessage::data(7, vec![9, 8, 7, 6, 5]);
        let bytes = msg.serialize();
        assert_eq!(RoeMessage::parse(&bytes).unwrap(), msg);
    }

    #[test]
    fn roe_truncated_rejected() {
        let bytes = [0x10, 0x00, 0x00, 0x0A]; // claims 10 payload, none follow
        assert!(RoeMessage::parse(&bytes).is_err());
    }

    #[test]
    fn roe_garbage_rejected() {
        assert!(RoeHeader::parse(&[0u8; 3]).is_err());
    }

    #[test]
    fn roe_overlong_rejected() {
        // Header claims 4-byte payload but 8 bytes follow.
        let mut bytes = vec![0x10, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01];
        bytes.extend_from_slice(&[0xFF; 8]);
        assert!(RoeMessage::parse(&bytes).is_err());
    }

    proptest::proptest! {
        #[test]
        fn prop_roe_roundtrip(ver in 0u8..16, pc in any::<u16>(), fid in any::<u32>(), payload in proptest::collection::vec(any::<u8>(), 0..400)) {
            let msg = RoeMessage {
                header: RoeHeader {
                    version: ver,
                    roe_type: RoeType::Data,
                    payload_count: payload.len() as u16,
                    flow_id: fid,
                },
                payload,
            };
            // pc is ignored for roundtrip if we rebuild from payload len; only
            // assert header roundtrip here.
            let _ = pc;
            prop_assert_eq!(RoeHeader::parse(&msg.header.serialize()).unwrap(), msg.header);
            prop_assert_eq!(RoeMessage::parse(&msg.serialize()).unwrap(), msg);
        }
    }
}
