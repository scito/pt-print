// SPDX-License-Identifier: GPL-3.0-only
//! Resolution of a label across and along the tape (FR-PRN-07).

/// Resolution in dpi across the tape (the print head, y of a [`Bitmap`](crate::Bitmap)) and
/// along the tape (raster lines, x). Both are the same except in high resolution, where the
/// printer prints twice the dpi along the tape (Brother reference 2.3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    /// Across the tape.
    pub across: u32,
    /// Along the tape.
    pub along: u32,
}

impl Resolution {
    /// The same resolution in both directions.
    pub const fn square(dpi: u32) -> Self {
        Self {
            across: dpi,
            along: dpi,
        }
    }

    /// High resolution: twice `dpi` along the tape (FR-PRN-07).
    pub const fn high(dpi: u32) -> Self {
        Self {
            across: dpi,
            along: dpi.saturating_mul(2),
        }
    }

    /// How many raster lines along the tape correspond to one pixel across: 1, or 2 in high
    /// resolution.
    pub fn stretch(self) -> u32 {
        (self.along / self.across.max(1)).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_prn_07_stretch() {
        assert_eq!(Resolution::square(180).stretch(), 1);
        assert_eq!(
            Resolution::high(180),
            Resolution {
                across: 180,
                along: 360
            }
        );
        assert_eq!(Resolution::high(360).stretch(), 2);
        assert_eq!(Resolution::square(0).stretch(), 1);
    }
}
