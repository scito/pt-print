// SPDX-License-Identifier: GPL-3.0-only
//! Cut mark, padding, middle mark and vertical line (FR-MRK-01…04).

use crate::bitmap::Bitmap;
use crate::length::Length;
use crate::resolution::Resolution;

/// Length of the cut mark image in pixels (FR-MRK-01).
const CUTMARK_LENGTH: u32 = 9;

/// Column of the cut mark line (FR-MRK-01).
const CUTMARK_X: u32 = 5;

/// Period of the dash pattern; the last half of each period is black (FR-MRK-01).
const DASH_PERIOD: u32 = 6;

/// Length of the middle mark (FR-MRK-03).
const MIDDLEMARK: Length = Length::mm(1);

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
    bitmap.fill(0, 0, length, height);
    bitmap
}

/// Length of the middle mark in pixels: 1 mm at the `dpi` across the tape (FR-MRK-03).
pub fn middlemark_length(dpi: u32) -> u32 {
    MIDDLEMARK.to_px(dpi)
}

/// Draws the middle mark at the top and bottom edge of the tape in the middle of `image`, which
/// stays where it is printed if it is lower than the tape; without an image a white image of 1 mm
/// along the tape is created (FR-MRK-03). `on_black`: whether the ground of a
/// column is black (`--invert`), where the mark is white (FR-OUT-07). `overlap`: rows of `image`
/// beyond each edge of the tape, which stay without a mark (FR-OUT-08).
pub fn middlemark(
    image: Option<Bitmap>,
    print_width: u32,
    resolution: Resolution,
    overlap: u32,
    on_black: impl Fn(u32) -> bool,
) -> Bitmap {
    let length = middlemark_length(resolution.across);
    let rows = print_width + 2 * overlap;
    let mut image = match image {
        Some(image) => image.centered_across(rows),
        None => Bitmap::new(MIDDLEMARK.to_px(resolution.along), rows),
    };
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
        assert_eq!(middlemark_length(203), 8);
    }

    #[test]
    fn fr_mrk_03_on_image_and_alone() {
        let resolution = Resolution::square(180);
        let mark = middlemark(Some(Bitmap::new(20, 30)), 30, resolution, 0, |_| false);
        // top: offsets 3..=5, bottom: 23 + 3..=5
        let column: Vec<u32> = (0..30).filter(|&y| mark.get(10, y)).collect();
        assert_eq!(column, [3, 4, 5, 26, 27, 28]);
        let alone = middlemark(None, 30, resolution, 0, |_| false);
        assert_eq!((alone.width(), alone.height()), (7, 30));
        assert!(alone.get(3, 3));
        // in high resolution the same 1 mm across the tape, twice the dots along it
        let high = middlemark(None, 30, Resolution::high(180), 0, |_| false);
        assert_eq!((high.width(), high.height()), (14, 30));
        let column: Vec<u32> = (0..30).filter(|&y| high.get(7, y)).collect();
        assert_eq!(column, [3, 4, 5, 26, 27, 28]);
    }
}
