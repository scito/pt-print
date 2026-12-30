// SPDX-License-Identifier: GPL-3.0-only
//! Tape table (spec appendix B; decision E13/Q-03: same table for all models).

/// One tape width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapeInfo {
    /// Width in mm as reported in status byte 10.
    pub status_mm: u8,
    /// Width in mm as printed on the cassette: the tape that the status calls 4 mm is 3.5 mm wide.
    pub width_mm: &'static str,
    /// The dots across the tape at 180 dpi (Brother references 2.3.2).
    at_180: TapeDots,
    /// The dots across the tape at 360 dpi (Ref-P900 2.3.2).
    at_360: TapeDots,
}

/// The dots across a tape at one resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapeDots {
    /// Printable pixels.
    pub px: u16,
    /// Width of the tape itself (FR-OUT-08); `None` if the references do not name it.
    pub full: Option<u16>,
}

/// Dots of the print head of the 180 dpi models with a Brother reference (2.3.5).
const HEAD_180: u16 = 128;

const fn tape(status_mm: u8, width_mm: &'static str, px_180: u16, px_360: u16) -> TapeInfo {
    TapeInfo {
        status_mm,
        width_mm,
        at_180: TapeDots {
            px: px_180,
            full: None,
        },
        at_360: TapeDots {
            px: px_360,
            full: None,
        },
    }
}

impl TapeInfo {
    /// The same tape with its whole width in dots (Brother references 2.3.2).
    const fn full(self, full_180: Option<u16>, full_360: u16) -> Self {
        Self {
            at_180: TapeDots {
                full: full_180,
                ..self.at_180
            },
            at_360: TapeDots {
                full: Some(full_360),
                ..self.at_360
            },
            ..self
        }
    }

    /// The dots across the tape at `dpi`; `None` if the table has no values for it.
    #[must_use]
    pub fn at(&self, dpi: u32) -> Option<TapeDots> {
        match dpi {
            180 => Some(self.at_180),
            360 => Some(self.at_360),
            _ => None,
        }
    }

    /// Printable pixels at `dpi`; `None` if the table has no value for it.
    #[must_use]
    pub fn px(&self, dpi: u16) -> Option<u16> {
        self.at(dpi.into()).map(|dots| dots.px)
    }

    /// The whole width of the tape at 180 dpi, at most the print head (FR-OUT-08,
    /// `--force-tape-width`); `None` if it is not known.
    #[must_use]
    pub fn printable_180(&self) -> Option<u32> {
        let full = self.at_180.full?;
        Some(u32::from(full.min(HEAD_180)))
    }

    /// The strip at each edge of the tape outside a label of `print_width` dots at `dpi`, from
    /// where `--vmargin` counts (FR-OUT-06, Q-167); 0 if the width of the tape is not known.
    #[must_use]
    pub fn edge(&self, dpi: u32, print_width: u32) -> u32 {
        let full = self.at(dpi).and_then(|dots| dots.full);
        full.map_or(0, |full| u32::from(full).saturating_sub(print_width) / 2)
    }
}

/// All known tape widths.
pub const TAPES: &[TapeInfo] = &[
    tape(4, "3.5", 24, 48).full(Some(24), 48),
    tape(6, "6", 32, 64).full(Some(42), 84),
    tape(9, "9", 52, 106).full(Some(64), 128),
    tape(12, "12", 76, 150).full(Some(84), 170),
    tape(18, "18", 120, 234).full(Some(128), 256),
    tape(21, "21", 124, 248),
    tape(24, "24", 128, 320).full(Some(170), 340),
    tape(36, "36", 192, 454).full(None, 512),
];

/// Finds the tape for a width from status byte 10.
pub fn find_by_mm(status_mm: u8) -> Option<&'static TapeInfo> {
    TAPES.iter().find(|tape| tape.status_mm == status_mm)
}

/// Finds the tape whose printable width at 180 dpi is `px_180` (`--force-tape-width`).
pub fn find_by_px_180(px_180: u32) -> Option<&'static TapeInfo> {
    TAPES
        .iter()
        .find(|tape| u32::from(tape.at_180.px) == px_180)
}

/// Whether the media type of the status is heat shrink tube: `11` or `17` (Ref. 4 "ESC i S").
pub fn is_heat_shrink(media_type: u8) -> bool {
    matches!(media_type, 0x11 | 0x17)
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
        let heat_shrink = media_type.is_some_and(is_heat_shrink);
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
    fn fr_out_06_edge() {
        let edges = |dpi| -> Vec<u32> {
            TAPES
                .iter()
                .map(|tape| tape.edge(dpi, u32::from(tape.at(dpi).unwrap().px)))
                .collect()
        };
        // 3.5, 6, 9, 12, 18, 21 (not in the references), 24, 36 mm (only at 360 dpi)
        assert_eq!(edges(180), [0, 5, 6, 4, 4, 0, 21, 0]);
        assert_eq!(edges(360), [0, 10, 11, 10, 11, 0, 10, 29]);
        // --full-width: nothing is left
        let tape = find_by_px_180(76).unwrap();
        assert_eq!((tape.status_mm, tape.edge(180, 84)), (12, 0));
        assert_eq!(find_by_px_180(100), None);
    }

    #[test]
    fn fr_out_08_full_width() {
        let whole = |px| find_by_px_180(px).and_then(TapeInfo::printable_180);
        for (px, full) in [
            (24, 24),
            (32, 42),
            (52, 64),
            (76, 84),
            (120, 128),
            (128, 128),
        ] {
            assert_eq!(whole(px), Some(full), "{px}");
        }
        // 21 mm: not in the references; 100: no tape
        assert_eq!(whole(124), None);
        assert_eq!(whole(100), None);
        let full: Vec<_> = TAPES.iter().filter_map(|tape| tape.at_360.full).collect();
        assert_eq!(full, [48, 84, 128, 170, 256, 340, 512]);
        // never narrower than the print width
        for tape in TAPES {
            for dots in [tape.at_180, tape.at_360] {
                assert!(dots.full.is_none_or(|full| full >= dots.px));
            }
        }
    }

    #[test]
    fn appendix_b_12mm_and_24mm() {
        assert_eq!(
            find_by_mm(12).map(|t| (t.at_180.px, t.at_360.px)),
            Some((76, 150))
        );
        assert_eq!(
            find_by_mm(24).map(|t| (t.at_180.px, t.at_360.px)),
            Some((128, 320))
        );
        assert!(find_by_mm(5).is_none());
    }
}
