// SPDX-License-Identifier: GPL-3.0-only
//! Tape table (spec appendix B; decision E13/Q-03: same table for all models).

/// One tape width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapeInfo {
    /// Width in mm as reported in status byte 10.
    pub status_mm: u8,
    /// Printable pixels at 180 dpi.
    pub px_180: u16,
    /// Printable pixels at 360 dpi.
    pub px_360: u16,
    /// Margin in tenths of a millimetre.
    pub margin_tenth_mm: u16,
}

const fn tape(status_mm: u8, px_180: u16, px_360: u16, margin_tenth_mm: u16) -> TapeInfo {
    TapeInfo {
        status_mm,
        px_180,
        px_360,
        margin_tenth_mm,
    }
}

/// All known tape widths.
pub const TAPES: &[TapeInfo] = &[
    tape(4, 24, 48, 5),
    tape(6, 32, 64, 10),
    tape(9, 52, 106, 10),
    tape(12, 76, 150, 20),
    tape(18, 120, 234, 30),
    tape(21, 124, 248, 30),
    tape(24, 128, 320, 30),
    tape(36, 192, 454, 45),
];

/// Finds the tape for a width from status byte 10.
pub fn find_by_mm(status_mm: u8) -> Option<&'static TapeInfo> {
    TAPES.iter().find(|tape| tape.status_mm == status_mm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appendix_b_12mm_and_24mm() {
        assert_eq!(
            find_by_mm(12).map(|t| (t.px_180, t.px_360)),
            Some((76, 150))
        );
        assert_eq!(
            find_by_mm(24).map(|t| (t.px_180, t.px_360)),
            Some((128, 320))
        );
        assert!(find_by_mm(5).is_none());
    }
}
