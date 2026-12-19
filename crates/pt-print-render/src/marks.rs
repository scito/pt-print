// SPDX-License-Identifier: GPL-3.0-only
//! Cut mark, padding, middle mark and vertical line (FR-MRK-01…04).

use crate::bitmap::Bitmap;

/// Length of the cut mark image in pixels (FR-MRK-01).
const CUTMARK_LENGTH: u32 = 9;

/// Column of the cut mark line (FR-MRK-01).
const CUTMARK_X: u32 = 5;

/// Period of the dash pattern; the last half of each period is black (FR-MRK-01).
const DASH_PERIOD: u32 = 6;

/// Millimetres per inch.
const MM_PER_INCH: f64 = 25.4;

/// Length of the middle mark in mm (FR-MRK-03).
const MIDDLEMARK_MM: f64 = 1.0;

fn dashed(position: u32) -> bool {
    position % DASH_PERIOD >= DASH_PERIOD / 2
}

/// A 9 px long image with a dashed vertical line at x = 5 (FR-MRK-01).
pub fn cutmark(print_width: u32) -> Bitmap {
    let mut bitmap = Bitmap::new(CUTMARK_LENGTH, print_width);
    for y in (0..print_width).filter(|&y| dashed(y)) {
        bitmap.set(CUTMARK_X, y, true);
    }
    bitmap
}

/// White space of `length` pixels (FR-MRK-02; the range is the rule V27 of the core).
pub fn padding(print_width: u32, length: u32) -> Bitmap {
    Bitmap::new(length, print_width)
}

/// A black area of `length` pixels over the whole height: a vertical line or bar (FR-MRK-04).
pub fn vline(height: u32, length: u32) -> Bitmap {
    let mut bitmap = Bitmap::new(length, height);
    for y in 0..height {
        for x in 0..length {
            bitmap.set(x, y, true);
        }
    }
    bitmap
}

/// Length of the middle mark in pixels: 1 mm at `dpi` (FR-MRK-03).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn middlemark_length(dpi: u32) -> u32 {
    (f64::from(dpi) / MM_PER_INCH * MIDDLEMARK_MM).round() as u32
}

/// Draws the middle mark at the top and bottom edge in the middle of `image`; without an image a
/// white image of the mark length is created (FR-MRK-03). `on_black`: whether the ground of a
/// column is black (`--invert`), where the mark is white (FR-OUT-07). `overlap`: rows of `image`
/// beyond each edge of the tape, which stay without a mark (FR-OUT-08).
pub fn middlemark(
    image: Option<Bitmap>,
    print_width: u32,
    dpi: u32,
    overlap: u32,
    on_black: impl Fn(u32) -> bool,
) -> Bitmap {
    let length = middlemark_length(dpi);
    let mut image = image.unwrap_or_else(|| Bitmap::new(length, print_width + 2 * overlap));
    let x = image.width() / 2;
    let height = image.height().saturating_sub(2 * overlap);
    let black = !on_black(x);
    for offset in (0..length.min(height)).filter(|&offset| dashed(offset)) {
        image.set(x, overlap + offset, black);
        image.set(x, overlap + height - length.min(height) + offset, black);
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_mrk_01_cutmark_pattern() {
        let mark = cutmark(12);
        assert_eq!((mark.width(), mark.height()), (9, 12));
        let column: Vec<bool> = (0..12).map(|y| mark.get(5, y)).collect();
        assert_eq!(
            column,
            [
                false, false, false, true, true, true, false, false, false, true, true, true
            ]
        );
        assert_eq!(mark.count_black(), 6);
    }

    #[test]
    fn fr_mrk_02_padding_is_white() {
        let pad = padding(76, 10);
        assert_eq!((pad.width(), pad.height(), pad.count_black()), (10, 76, 0));
    }

    #[test]
    fn fr_mrk_04_vline_is_black() {
        let line = vline(76, 1);
        assert_eq!(
            (line.width(), line.height(), line.count_black()),
            (1, 76, 76)
        );
        assert_eq!(vline(76, 14).count_black(), 14 * 76);
    }

    #[test]
    fn fr_mrk_03_length() {
        assert_eq!(middlemark_length(180), 7);
        assert_eq!(middlemark_length(360), 14);
        assert_eq!(middlemark_length(203), 8);
    }

    #[test]
    fn fr_mrk_03_on_image_and_alone() {
        let mark = middlemark(Some(Bitmap::new(20, 30)), 30, 180, 0, |_| false);
        // top: offsets 3..=5, bottom: 23 + 3..=5
        let column: Vec<u32> = (0..30).filter(|&y| mark.get(10, y)).collect();
        assert_eq!(column, [3, 4, 5, 26, 27, 28]);
        let alone = middlemark(None, 30, 180, 0, |_| false);
        assert_eq!((alone.width(), alone.height()), (7, 30));
        assert!(alone.get(3, 3));
    }
}
