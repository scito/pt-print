// SPDX-License-Identifier: GPL-3.0-only
//! Raster lines (FR-PRN-01, Ref. 2.3.5, 4 "G").
//!
//! The label is sent column by column: image column x becomes raster line x. Pixel row y of the
//! image (0 = top) is print pixel `i = height - 1 - y` (0 = bottom row), which sets bit
//! `p = offset + i` of the line buffer: byte `(len - 1) - p / 8`, bit `p % 8`, with
//! `offset = max_px / 2 - height / 2 + pin_offset`. The image is thus centred on the print head
//! like in the C version (E13).

/// A 1-bit label image as the protocol sees it: `length` raster lines of `height` pixels.
#[derive(Clone, PartialEq, Eq)]
pub struct RasterImage {
    length: u32,
    height: u32,
    /// Row-major, `length` columns per row, `true` = black.
    pixels: Vec<bool>,
}

impl std::fmt::Debug for RasterImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RasterImage({}x{})", self.length, self.height)
    }
}

impl RasterImage {
    /// Builds an image from a pixel function `black(x, y)`; x along the tape, y across (0 = top).
    pub fn from_fn(length: u32, height: u32, black: impl Fn(u32, u32) -> bool) -> Self {
        let pixels = (0..height)
            .flat_map(|y| (0..length).map(move |x| (x, y)))
            .map(|(x, y)| black(x, y))
            .collect();
        Self {
            length,
            height,
            pixels,
        }
    }

    /// A white image (used by `--cut`, FR-CUT).
    pub fn blank(length: u32, height: u32) -> Self {
        Self::from_fn(length, height, |_, _| false)
    }

    /// Number of raster lines (label length in pixels).
    pub fn length(&self) -> u32 {
        self.length
    }

    /// Height in pixels (across the tape).
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The image with each of the `count` raster lines from `start` sent twice (FR-PRN-10);
    /// lines beyond the end are left out.
    #[must_use]
    pub fn with_lines_doubled(&self, start: u32, count: u32) -> Self {
        let count = count.min(self.length.saturating_sub(start));
        Self::from_fn(self.length + count, self.height, |x, y| {
            let source = match x.checked_sub(start) {
                None => x,
                Some(after) if after < 2 * count => start + after / 2,
                Some(_) => x - count,
            };
            self.get(source, y)
        })
    }

    fn get(&self, x: u32, y: u32) -> bool {
        self.pixels[(y as usize) * (self.length as usize) + x as usize]
    }
}

/// Bit position of the lowest print pixel: `max_px / 2 - height / 2 + pin_offset` (FR-PRN-01).
pub fn offset(max_px: u16, height: u32, pin_offset: i16) -> i64 {
    i64::from(max_px / 2) - i64::from(height / 2) + i64::from(pin_offset)
}

/// The raw line buffer (`max_px / 8` bytes) of image column `x` (FR-PRN-01).
pub fn line(image: &RasterImage, x: u32, max_px: u16, pin_offset: i16) -> Vec<u8> {
    let len = usize::from(max_px / 8);
    let mut buffer = vec![0u8; len];
    let offset = offset(max_px, image.height(), pin_offset);
    for i in 0..image.height() {
        if !image.get(x, image.height() - 1 - i) {
            continue;
        }
        let Ok(p) = usize::try_from(offset + i64::from(i)) else {
            continue;
        };
        if p / 8 < len {
            buffer[len - 1 - p / 8] |= 1 << (p % 8);
        }
    }
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Print area of a TZe tape on the 128-pin head (Ref. 2.3.5): pins of left margin, print area
    /// and right margin, in the order of the bytes of a raster line (MSB first).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct PrintArea {
        /// Width in mm as in status byte 10.
        status_mm: u8,
        /// Pins before the print area.
        left: u16,
        /// Pins of the print area.
        pins: u16,
        /// Pins after the print area.
        right: u16,
    }

    /// Ref. 2.3.5, TZe tape, 180 dpi models (PT-E550W, PT-P750W, PT-P710BT).
    ///
    /// Not used for printing: the tape table of the C version applies to all models (E13, Q-03); the
    /// table documents and tests the position of the print area.
    const REFERENCE_PRINT_AREAS: &[PrintArea] = &[
        PrintArea {
            status_mm: 4,
            left: 52,
            pins: 24,
            right: 52,
        },
        PrintArea {
            status_mm: 6,
            left: 48,
            pins: 32,
            right: 48,
        },
        PrintArea {
            status_mm: 9,
            left: 39,
            pins: 50,
            right: 39,
        },
        PrintArea {
            status_mm: 12,
            left: 29,
            pins: 70,
            right: 29,
        },
        PrintArea {
            status_mm: 18,
            left: 8,
            pins: 112,
            right: 8,
        },
        PrintArea {
            status_mm: 24,
            left: 0,
            pins: 128,
            right: 0,
        },
    ];

    fn pins_set(line: &[u8]) -> Vec<usize> {
        // pin index in the order of the reference: byte 0 MSB = pin 0
        (0..line.len() * 8)
            .filter(|pin| line[pin / 8] & (0x80 >> (pin % 8)) != 0)
            .collect()
    }

    #[test]
    fn fr_prn_01_bit_position() {
        // height 1, max_px 128: offset 64 -> byte 15 - 8 = 7, bit 0
        let image = RasterImage::from_fn(1, 1, |_, _| true);
        let line = line(&image, 0, 128, 0);
        assert_eq!(line.len(), 16);
        assert_eq!(line[7], 0x01);
        assert_eq!(line.iter().filter(|&&b| b != 0).count(), 1);
    }

    #[test]
    fn fr_prn_01_bottom_row_is_lowest_bit() {
        // height 2: offset 63; bottom row (y = 1) -> p = 63, top row (y = 0) -> p = 64
        let bottom = RasterImage::from_fn(1, 2, |_, y| y == 1);
        assert_eq!(pins_set(&line(&bottom, 0, 128, 0)), [64]);
        let top = RasterImage::from_fn(1, 2, |_, y| y == 0);
        assert_eq!(pins_set(&line(&top, 0, 128, 0)), [63]);
    }

    #[test]
    fn fr_prn_01_pixels_outside_are_ignored() {
        let image = RasterImage::from_fn(1, 140, |_, _| true);
        assert_eq!(line(&image, 0, 128, 0), vec![0xFF; 16]);
        let shifted = RasterImage::from_fn(1, 8, |_, _| true);
        assert_eq!(pins_set(&line(&shifted, 0, 128, -100)), Vec::<usize>::new());
    }

    #[test]
    fn fr_prn_01_pin_offset_and_wide_heads() {
        // PT-P900Wc: max_px 560 -> 70 bytes, pin_offset -8
        let image = RasterImage::from_fn(1, 1, |_, _| true);
        let line = line(&image, 0, 560, -8);
        assert_eq!(line.len(), 70);
        assert_eq!(offset(560, 1, -8), 272);
        assert_eq!(line[69 - 272 / 8], 1 << (272 % 8));
    }

    #[test]
    fn nfr_13_print_areas_ref_2_3_5() {
        for area in REFERENCE_PRINT_AREAS {
            assert_eq!(area.left + area.pins + area.right, 128, "{area:?}");
            // An image as high as the print area lands exactly on it (centred, E13).
            let image = RasterImage::from_fn(1, u32::from(area.pins), |_, _| true);
            let pins = pins_set(&line(&image, 0, 128, 0));
            let expected: Vec<usize> =
                (usize::from(area.left)..usize::from(area.left + area.pins)).collect();
            assert_eq!(pins, expected, "{area:?}");
        }
    }
}
