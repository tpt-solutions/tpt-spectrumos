//! Forward error correction: LDPC and Polar encode/decode.
//!
//! This crate is safe-only — no `unsafe` carve-out — per the workspace
//! unsafe policy documented in `CONTRIBUTING.md`.

// GF(2) matrix/array access loops are intentionally indexed by position.
#![allow(clippy::needless_range_loop)]

pub mod ldpc;

pub mod polar;

use tpt_spectrumos_core::SpectrumError;

/// Encodes a bitstream into a codeword.
pub trait FecEncoder {
    /// Encode `bits` into an FEC-protected codeword.
    fn encode(&self, bits: &[u8]) -> Vec<u8>;
}

/// Decodes soft-decision log-likelihood ratios (LLRs) back into a bitstream.
pub trait FecDecoder {
    /// Decode `llrs` into the original message bits, or fail if the
    /// codeword is uncorrectable.
    fn decode(&self, llrs: &[f32]) -> Result<Vec<u8>, SpectrumError>;
}

pub use ldpc::{LdpcDecoder, LdpcEncoder};
pub use polar::{PolarDecoder, PolarEncoder};
