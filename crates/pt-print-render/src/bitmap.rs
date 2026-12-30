// SPDX-License-Identifier: GPL-3.0-only
//! 1-bit image: x runs along the tape (label length), y across the tape (`print_width`).

use image::{ImageFormat, Luma};

use crate::numeric::round_u32;
use crate::resolution::Resolution;

/// Luminance below which a pixel counts as black (FR-IMG-04).
const BLACK_THRESHOLD: u8 = 128;

/// A 1-bit image; `true` is black.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    width: u32,
    height: u32,
    pixels: Vec<bool>,
}

/// Palette of written PNGs: index 0 white, index 1 black (FR-IMG-04, FR-OUT-02).
const PALETTE: [u8; 6] = [255, 255, 255, 0, 0, 0];

/// Inch in metres, for the `pHYs` chunk.
const METRES_PER_INCH: f64 = 0.0254;

/// Errors when reading or writing PNG.
#[derive(Debug, thiserror::Error)]
pub enum PngError {
    /// The PNG could not be decoded.
    #[error(transparent)]
    Decode(#[from] image::ImageError),
    /// The PNG could not be encoded.
    #[error(transparent)]
    Encode(#[from] png::EncodingError),
}

fn dots_per_metre(dpi: u32) -> u32 {
    round_u32(f64::from(dpi) / METRES_PER_INCH)
}

impl Bitmap {
    /// A white image.
    pub fn new(width: u32, height: u32) -> Self {
        let len = usize::try_from(u64::from(width) * u64::from(height)).unwrap_or(usize::MAX);
        Self {
            width,
            height,
            pixels: vec![false; len],
        }
    }

    /// Length along the tape in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height across the tape in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Whether the pixel is black; pixels outside the image are white.
    pub fn get(&self, x: u32, y: u32) -> bool {
        self.index(x, y).is_some_and(|index| self.pixels[index])
    }

    /// Sets a pixel; pixels outside the image are ignored.
    pub fn set(&mut self, x: u32, y: u32, black: bool) {
        if let Some(index) = self.index(x, y) {
            self.pixels[index] = black;
        }
    }

    /// Number of black pixels.
    pub fn count_black(&self) -> usize {
        self.pixels.iter().filter(|&&black| black).count()
    }

    /// The positions of the black pixels, row by row.
    pub fn black(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let rows = (0..self.height).flat_map(|y| (0..self.width).map(move |x| (x, y)));
        rows.zip(&self.pixels)
            .filter_map(|(at, black)| black.then_some(at))
    }

    /// Makes the pixel black; positions outside the image, also negative ones, are ignored.
    pub fn dot(&mut self, x: impl Into<i64>, y: impl Into<i64>) {
        if let (Ok(x), Ok(y)) = (u32::try_from(x.into()), u32::try_from(y.into())) {
            self.set(x, y, true);
        }
    }

    /// Makes `width` × `height` pixels from (`x`, `y`) on black; what lies outside is cut off.
    pub fn fill(&mut self, x: impl Into<i64>, y: impl Into<i64>, width: u32, height: u32) {
        let inside = |from: i64, length: u32, size: u32| {
            let end = (from + i64::from(length)).clamp(0, i64::from(size));
            // both within the size of the image
            u32::try_from(from.max(0)).unwrap_or(size)..u32::try_from(end).unwrap_or(0)
        };
        let (columns, rows) = (
            inside(x.into(), width, self.width),
            inside(y.into(), height, self.height),
        );
        for y in rows {
            for x in columns.clone() {
                self.set(x, y, true);
            }
        }
    }

    /// Draws the black pixels of `other` with its top left corner at (`x`, `y`); what lies outside
    /// is cut off, its white pixels change nothing.
    pub fn draw(&mut self, other: &Self, x: impl Into<i64>, y: impl Into<i64>) {
        self.paint(other, x, y, true);
    }

    /// As [`draw`](Self::draw), in black or white.
    fn paint(&mut self, other: &Self, x: impl Into<i64>, y: impl Into<i64>, black: bool) {
        let (left, top) = (x.into(), y.into());
        for (x, y) in other.black() {
            let at = (left + i64::from(x), top + i64::from(y));
            if let (Ok(x), Ok(y)) = (u32::try_from(at.0), u32::try_from(at.1)) {
                self.set(x, y, black);
            }
        }
    }

    /// A white image of `width` × `height` with this one at (`x`, `y`): larger, moved or cut.
    #[must_use]
    pub fn placed(&self, width: u32, height: u32, x: impl Into<i64>, y: impl Into<i64>) -> Self {
        let mut image = Self::new(width, height);
        image.draw(self, x, y);
        image
    }

    /// The image turned by 90° clockwise: the left edge (label start) becomes the top edge and
    /// the height (tape width) becomes the width (FR-LP-01).
    #[must_use]
    pub fn rotate_clockwise(&self) -> Self {
        self.mapped(self.height, self.width, |x, y| (self.height - 1 - y, x))
    }

    /// The image turned by 90° counterclockwise: the top edge becomes the left edge (label
    /// start), text reads from bottom to top (FR-LAY-06).
    #[must_use]
    pub fn rotate_counterclockwise(&self) -> Self {
        self.mapped(self.height, self.width, |x, y| (y, self.width - 1 - x))
    }

    /// The image turned by 180° (FR-LAY-06).
    #[must_use]
    pub fn rotate_half(&self) -> Self {
        self.mapped(self.width, self.height, |x, y| {
            (self.width - 1 - x, self.height - 1 - y)
        })
    }

    /// An image of `width` × `height` with every black pixel where `place` moves it.
    fn mapped(&self, width: u32, height: u32, place: impl Fn(u32, u32) -> (u32, u32)) -> Self {
        let mut mapped = Self::new(width, height);
        for (x, y) in self.black() {
            let (x, y) = place(x, y);
            mapped.set(x, y, true);
        }
        mapped
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        (x < self.width && y < self.height)
            .then(|| usize::try_from(u64::from(y) * u64::from(self.width) + u64::from(x)).ok())
            .flatten()
    }

    /// Encodes the image as 1-bit palette PNG (index 0 white, 1 black) without resolution.
    ///
    /// # Errors
    /// [`PngError`] if encoding fails.
    pub fn to_png(&self) -> Result<Vec<u8>, PngError> {
        self.encode_png(None)
    }

    /// Encodes the image as 1-bit palette PNG (index 0 white, 1 black); with `resolution` it is
    /// stored in the `pHYs` chunk, x along and y across the tape (FR-OUT-02, FR-PRN-07).
    ///
    /// # Errors
    /// [`PngError`] if encoding fails.
    pub fn encode_png(&self, resolution: Option<Resolution>) -> Result<Vec<u8>, PngError> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::One);
        encoder.set_palette(PALETTE.to_vec());
        if let Some(resolution) = resolution {
            encoder.set_pixel_dims(Some(png::PixelDimensions {
                xppu: dots_per_metre(resolution.along),
                yppu: dots_per_metre(resolution.across),
                unit: png::Unit::Meter,
            }));
        }
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.packed_rows())?;
        writer.finish()?;
        Ok(bytes)
    }

    /// Rows with 8 pixels per byte, most significant bit first, padded to whole bytes.
    fn packed_rows(&self) -> Vec<u8> {
        let row_len = self.width.div_ceil(8) as usize;
        let mut data = vec![0u8; row_len * self.height as usize];
        for (x, y) in self.black() {
            data[y as usize * row_len + x as usize / 8] |= 0x80 >> (x % 8);
        }
        data
    }

    /// Every column `factor` times: the same length on the tape at `factor` times the resolution
    /// along the tape (FR-PRN-07).
    #[must_use]
    pub fn stretch_along(self, factor: u32) -> Self {
        if factor <= 1 {
            return self;
        }
        let mut stretched = Self::new(self.width.saturating_mul(factor), self.height);
        for (x, y) in self.black() {
            stretched.fill(x * factor, y, factor, 1);
        }
        stretched
    }

    /// The image mirrored along the tape: column x becomes column `width − 1 − x` (FR-OUT-04).
    #[must_use]
    pub fn mirror_along(&self) -> Self {
        self.mapped(self.width, self.height, |x, y| (self.width - 1 - x, y))
    }

    /// Black and white exchanged, `height` rows high: rows below the image count as white and
    /// become black (FR-OUT-07).
    #[must_use]
    pub fn inverted(&self, height: u32) -> Self {
        let mut inverted = Self::new(self.width, height);
        for y in 0..height {
            for x in 0..self.width {
                inverted.set(x, y, !self.get(x, y));
            }
        }
        inverted
    }

    /// `other` drawn on top of this image (FR-OUT-10): as long and as high as the larger one, both
    /// centered along the tape (an odd column at the end) and aligned at the top. The black dots of
    /// `other` become black, or white with `cut_out`; its white dots change nothing.
    #[must_use]
    pub fn overlaid(&self, other: &Self, cut_out: bool) -> Self {
        let mut both = Self::new(self.width.max(other.width), self.height.max(other.height));
        for (image, black) in [(self, true), (other, !cut_out)] {
            both.paint(image, (both.width - image.width) / 2, 0, black);
        }
        both
    }

    /// `rows` rows more at the top and bottom edge, black where `top` or `bottom` says so
    /// (the overlap of `--full-width`, FR-OUT-08).
    #[must_use]
    pub fn with_overlap(self, rows: u32, top: bool, bottom: bool) -> Self {
        if rows == 0 {
            return self;
        }
        let height = self.height + 2 * rows;
        let mut extended = self.placed(self.width, height, 0, rows);
        for (black, first) in [(top, 0), (bottom, height - rows)] {
            if black {
                extended.fill(0, first, self.width, rows);
            }
        }
        extended
    }

    /// The image without the rows of [`with_overlap`](Self::with_overlap): what is on the tape.
    #[must_use]
    pub fn without_overlap(&self, rows: u32) -> Self {
        let height = self.height.saturating_sub(2 * rows);
        self.placed(self.width, height, 0, -i64::from(rows))
    }

    /// Every row `factor` times: the preview of a high resolution label in its real proportions
    /// (FR-PRN-07).
    #[must_use]
    pub fn stretch_across(self, factor: u32) -> Self {
        if factor <= 1 {
            return self;
        }
        let mut stretched = Self::new(self.width, self.height.saturating_mul(factor));
        for (x, y) in self.black() {
            stretched.fill(x, y * factor, 1, factor);
        }
        stretched
    }

    /// Decodes a PNG; luminance below 128 is black.
    ///
    /// # Errors
    /// [`PngError`] if the data is not a readable PNG.
    pub fn from_png(bytes: &[u8]) -> Result<Self, PngError> {
        let image = image::load_from_memory_with_format(bytes, ImageFormat::Png)?.to_luma8();
        let mut bitmap = Self::new(image.width(), image.height());
        for (x, y, Luma([lum])) in image.enumerate_pixels() {
            bitmap.set(x, y, *lum < BLACK_THRESHOLD);
        }
        Ok(bitmap)
    }

    /// The image as text, `#` for black and `.` for white, one line per row.
    pub fn to_ascii(&self) -> String {
        let mut text = String::new();
        for y in 0..self.height {
            text.extend((0..self.width).map(|x| if self.get(x, y) { '#' } else { '.' }));
            text.push('\n');
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_and_bounds() {
        let mut bitmap = Bitmap::new(3, 2);
        bitmap.set(2, 1, true);
        bitmap.set(5, 5, true);
        assert!(bitmap.get(2, 1));
        assert!(!bitmap.get(5, 5));
        assert_eq!(bitmap.count_black(), 1);
        assert_eq!(bitmap.to_ascii(), "...\n..#\n");
    }

    /// `.` and `#` as in [`Bitmap::to_ascii`].
    fn image(rows: &[&str]) -> Bitmap {
        let mut bitmap = Bitmap::new(
            u32::try_from(rows[0].len()).unwrap(),
            u32::try_from(rows.len()).unwrap(),
        );
        for (y, row) in (0..).zip(rows) {
            for (x, _) in (0..).zip(row.bytes()).filter(|(_, byte)| *byte == b'#') {
                bitmap.set(x, y, true);
            }
        }
        bitmap
    }

    #[test]
    fn nfr_10_draw_cuts_at_every_side() {
        let part = image(&["##", "#."]);
        for (x, y, expected) in [
            (0, 0, ["##.", "#..", "..."]),
            (-1, 0, ["#..", "...", "..."]),
            (2, 0, ["..#", "..#", "..."]),
            (1, -1, [".#.", "...", "..."]),
            (1, 2, ["...", "...", ".##"]),
            (-2, 5, ["...", "...", "..."]),
        ] {
            assert_eq!(part.placed(3, 3, x, y), image(&expected), "{x} {y}");
        }
        // white pixels change nothing
        let mut target = image(&["..", ".#"]);
        target.draw(&part, 0, 0);
        assert_eq!(target, image(&["##", "##"]));
        assert_eq!(part.black().collect::<Vec<_>>(), [(0, 0), (1, 0), (0, 1)]);
    }

    #[test]
    fn nfr_10_fill_and_dot_cut_at_every_side() {
        for (x, y, width, height, expected) in [
            (1, 1, 1, 1, ["...", ".#.", "..."]),
            (-1, -1, 2, 3, ["#..", "#..", "..."]),
            (2, 1, 9, 9, ["...", "..#", "..#"]),
            (0, 0, 0, 3, ["...", "...", "..."]),
            (-5, 0, 2, 2, ["...", "...", "..."]),
            (5, 5, 2, 2, ["...", "...", "..."]),
        ] {
            let mut bitmap = Bitmap::new(3, 3);
            bitmap.fill(x, y, width, height);
            assert_eq!(bitmap, image(&expected), "{x} {y} {width} {height}");
        }
        let mut bitmap = Bitmap::new(2, 1);
        for (x, y) in [(-1, 0), (0, -1), (2, 0), (0, 1), (1, 0)] {
            bitmap.dot(x, y);
        }
        assert_eq!(bitmap, image(&[".#"]));
    }

    #[test]
    fn fr_lp_01_rotate_clockwise() {
        // 3 long, 2 high; black at the label start, top edge.
        let mut bitmap = Bitmap::new(3, 2);
        bitmap.set(0, 0, true);
        bitmap.set(2, 1, true);
        let rotated = bitmap.rotate_clockwise();
        assert_eq!((rotated.width(), rotated.height()), (2, 3));
        // Label start comes first (top), the top edge of the tape goes to the right.
        assert!(rotated.get(1, 0));
        assert!(rotated.get(0, 2));
        assert_eq!(rotated.count_black(), 2);
        assert_eq!(
            rotated
                .rotate_clockwise()
                .rotate_clockwise()
                .rotate_clockwise(),
            bitmap
        );
    }

    #[test]
    fn fr_lay_06_rotate_counterclockwise_and_half() {
        let mut bitmap = Bitmap::new(3, 2);
        bitmap.set(0, 0, true);
        bitmap.set(2, 1, true);
        let rotated = bitmap.rotate_counterclockwise();
        assert_eq!((rotated.width(), rotated.height()), (2, 3));
        // the top edge becomes the left edge, the start of a line the bottom
        assert!(rotated.get(0, 2));
        assert!(rotated.get(1, 0));
        assert_eq!(rotated.rotate_clockwise(), bitmap);
        let half = bitmap.rotate_half();
        assert!(half.get(2, 1) && half.get(0, 0) && half.count_black() == 2);
        assert_eq!(half, rotated.rotate_counterclockwise());
    }

    #[test]
    fn png_roundtrip() {
        let mut bitmap = Bitmap::new(4, 3);
        bitmap.set(0, 0, true);
        bitmap.set(3, 2, true);
        let png = bitmap.to_png().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(Bitmap::from_png(&png).unwrap(), bitmap);
    }

    #[test]
    fn fr_out_02_one_bit_palette_with_resolution() {
        let mut bitmap = Bitmap::new(10, 2);
        bitmap.set(9, 1, true);
        let png = bitmap.encode_png(Some(Resolution::square(180))).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!(info.color_type, png::ColorType::Indexed);
        assert_eq!(info.bit_depth, png::BitDepth::One);
        assert_eq!(info.palette.as_deref(), Some(&PALETTE[..]));
        let dims = info.pixel_dims.unwrap();
        assert_eq!((dims.xppu, dims.unit), (7087, png::Unit::Meter));
        assert_eq!(Bitmap::from_png(&png).unwrap(), bitmap);
    }

    #[test]
    fn from_png_rejects_garbage() {
        assert!(Bitmap::from_png(b"not a png").is_err());
    }
}
