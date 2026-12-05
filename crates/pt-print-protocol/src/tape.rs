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

/// The longest label in raster lines (Brother references 2.3.4, spec FR-PRN-06, Q-120).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaximumLength {
    /// Raster lines at the given resolution.
    pub dots: u32,
    /// Heat shrink tube (500 mm) instead of tape (1000 mm).
    pub heat_shrink: bool,
}

/// Maximum length on tape at 180 dpi: 1000 mm (Ref. 2.3.4; the smallest value of the references,
/// Ref-E5 gives 7087).
const MAX_TAPE_DOTS_180: u64 = 7086;
/// Maximum length on heat shrink tube at 180 dpi: 500 mm (Ref. 2.3.4).
const MAX_HEAT_SHRINK_DOTS_180: u64 = 3543;

impl MaximumLength {
    /// The maximum at `dpi` along the tape for the media type of the status (`None` without a
    /// status: tape). Heat shrink tube is media type `11` or `17` (Ref. 4 "ESC i S").
    pub fn new(dpi: u32, media_type: Option<u8>) -> Self {
        let heat_shrink = matches!(media_type, Some(0x11 | 0x17));
        let dots_180 = if heat_shrink {
            MAX_HEAT_SHRINK_DOTS_180
        } else {
            MAX_TAPE_DOTS_180
        };
        let dots = u32::try_from(dots_180 * u64::from(dpi) / 180).unwrap_or(u32::MAX);
        Self { dots, heat_shrink }
    }

    /// The maximum in millimetres: 1000, on heat shrink tube 500.
    pub fn mm(self) -> u32 {
        if self.heat_shrink { 500 } else { 1000 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_prn_06_maximum_length() {
        let tape = MaximumLength::new(180, Some(0x01));
        assert_eq!((tape.dots, tape.mm()), (7086, 1000));
        assert_eq!(MaximumLength::new(180, None), tape);
        // At 360 dpi within Ref-P900 (14173) and Ref-P710 high resolution (14172).
        assert_eq!(MaximumLength::new(360, None).dots, 14172);
        for media in [0x11, 0x17] {
            let tube = MaximumLength::new(180, Some(media));
            assert_eq!((tube.dots, tube.mm(), tube.heat_shrink), (3543, 500, true));
        }
    }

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
