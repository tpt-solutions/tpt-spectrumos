//! HARQ (Hybrid Automatic Repeat reQuest) process state machine.
//!
//! Models the 3GPP downlink HARQ process: a New Data Indicator (NDI) toggle
//! on each new transmission, redundancy-version (RV) cycling across
//! retransmissions, and ACK/NACK handling that decides whether to keep waiting
//! for a retransmission or to accept the current soft-combined payload.

/// Redundancy version (3GPP RV values 0,1,2,3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedundancyVersion {
    /// RV0.
    Rv0,
    /// RV1.
    Rv1,
    /// RV2.
    Rv2,
    /// RV3.
    Rv3,
}

impl RedundancyVersion {
    /// RV cycle order used by 3GPP for incremental redundancy.
    const CYCLE: [RedundancyVersion; 4] = [
        RedundancyVersion::Rv0,
        RedundancyVersion::Rv2,
        RedundancyVersion::Rv3,
        RedundancyVersion::Rv1,
    ];

    /// RV at the given cycle index (wraps mod 4).
    pub fn at(index: usize) -> Self {
        Self::CYCLE[index % 4]
    }
}

/// Outcome of feeding an ACK/NACK into a HARQ process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarqOutcome {
    /// Transmission acknowledged; process is now idle and a new TB may start.
    Acked,
    /// NACK received: a retransmission is expected (RV will advance).
    NackRetransmit,
}

/// A single HARQ process state machine.
#[derive(Debug, Clone)]
pub struct HarqProcess {
    /// Process id.
    pub id: usize,
    /// New Data Indicator: true means the current TB is new (not a
    /// retransmission of the previous).
    ndi: bool,
    /// Number of transmissions attempted for the current TB (0 = idle).
    tx_count: usize,
    /// Whether a transport block is currently outstanding.
    active: bool,
}

impl HarqProcess {
    /// Create a fresh, idle HARQ process.
    pub fn new(id: usize) -> Self {
        Self {
            id,
            ndi: false,
            tx_count: 0,
            active: false,
        }
    }

    /// Start a new transport block. Toggles the NDI so the receiver treats
    /// this as a fresh TB, and resets the transmission counter and RV.
    pub fn start_new(&mut self) {
        self.ndi = !self.ndi;
        self.tx_count = 0;
        self.active = true;
    }

    /// The redundancy version to use for the next transmission.
    pub fn current_rv(&self) -> RedundancyVersion {
        RedundancyVersion::at(self.tx_count)
    }

    /// Current New Data Indicator value.
    pub fn ndi(&self) -> bool {
        self.ndi
    }

    /// Whether a TB is currently outstanding (awaiting ACK/NACK).
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Number of transmissions so far for the current TB.
    pub fn tx_count(&self) -> usize {
        self.tx_count
    }

    /// Feed an ACK/NACK. On ACK the process goes idle; on NACK it advances the
    /// RV and increments the transmission counter (capping at 4 attempts).
    pub fn ack_nack(&mut self, ack: bool) -> HarqOutcome {
        if ack {
            self.active = false;
            self.tx_count = 0;
            HarqOutcome::Acked
        } else {
            self.tx_count = (self.tx_count + 1).min(3);
            if self.tx_count >= 3 {
                // Give up after 4 total attempts (0..=3); mark idle.
                self.active = false;
                HarqOutcome::NackRetransmit
            } else {
                HarqOutcome::NackRetransmit
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ndi_toggles_on_new() {
        let mut h = HarqProcess::new(0);
        let before = h.ndi();
        h.start_new();
        assert_ne!(h.ndi(), before);
        assert!(h.is_active());
        assert_eq!(h.current_rv(), RedundancyVersion::Rv0);
    }

    #[test]
    fn rv_cycles_on_nack() {
        let mut h = HarqProcess::new(1);
        h.start_new();
        assert_eq!(h.current_rv(), RedundancyVersion::Rv0);
        h.ack_nack(false);
        assert_eq!(h.current_rv(), RedundancyVersion::Rv2);
        h.ack_nack(false);
        assert_eq!(h.current_rv(), RedundancyVersion::Rv3);
    }

    #[test]
    fn ack_clears_active() {
        let mut h = HarqProcess::new(2);
        h.start_new();
        assert!(h.is_active());
        assert_eq!(h.ack_nack(true), HarqOutcome::Acked);
        assert!(!h.is_active());
    }
}
