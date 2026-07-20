//! Resource-grid mapping of modulation symbols to subcarriers/OFDM symbols.

use tpt_spectrumos_core::IqSample;

/// A time-frequency resource grid of `SUBCARRIERS` x `SYMBOLS` I/Q samples.
pub struct ResourceGrid<const SUBCARRIERS: usize, const SYMBOLS: usize> {
    cells: Vec<IqSample>,
}

impl<const SUBCARRIERS: usize, const SYMBOLS: usize> ResourceGrid<SUBCARRIERS, SYMBOLS> {
    /// Creates an empty (all-zero) resource grid.
    pub fn new() -> Self {
        Self {
            cells: vec![IqSample::default(); SUBCARRIERS * SYMBOLS],
        }
    }

    /// Total number of resource elements.
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Whether the grid is empty (always false for fixed-size grids).
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Write a modulation symbol at the given `(subcarrier, ofdm_symbol)`.
    pub fn write(&mut self, subcarrier: usize, symbol: usize, value: IqSample) {
        assert!(subcarrier < SUBCARRIERS, "subcarrier out of range");
        assert!(symbol < SYMBOLS, "ofdm symbol out of range");
        self.cells[symbol * SUBCARRIERS + subcarrier] = value;
    }

    /// Read a modulation symbol at the given `(subcarrier, ofdm_symbol)`.
    pub fn read(&self, subcarrier: usize, symbol: usize) -> IqSample {
        assert!(subcarrier < SUBCARRIERS, "subcarrier out of range");
        assert!(symbol < SYMBOLS, "ofdm symbol out of range");
        self.cells[symbol * SUBCARRIERS + subcarrier]
    }

    /// Iterate over all cells row-major (symbol by subcarrier).
    pub fn cells(&self) -> &[IqSample] {
        &self.cells
    }
}

impl<const SUBCARRIERS: usize, const SYMBOLS: usize> Default
    for ResourceGrid<SUBCARRIERS, SYMBOLS>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_roundtrip() {
        let mut grid = ResourceGrid::<4, 3>::new();
        let s = IqSample::new(1.5, -2.5);
        grid.write(2, 1, s);
        assert_eq!(grid.read(2, 1), s);
        // Unwritten cells remain zero.
        assert_eq!(grid.read(0, 0), IqSample::default());
        assert_eq!(grid.len(), 12);
    }

    #[test]
    #[should_panic]
    fn out_of_range_panics() {
        let grid = ResourceGrid::<2, 2>::new();
        let _ = grid.read(5, 0);
    }
}
