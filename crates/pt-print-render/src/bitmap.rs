//! 1-bit image: x runs along the tape (label length), y across the tape (`print_width`).

use std::io::Cursor;

use image::{GrayImage, ImageFormat, Luma};

/// Luminance below which a pixel counts as black (FA-IMG-04).
const BLACK_THRESHOLD: u8 = 128;

/// A 1-bit image; `true` is black.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    width: u32,
    height: u32,
    pixels: Vec<bool>,
}

/// Errors when reading or writing PNG.
#[derive(Debug, thiserror::Error)]
pub enum PngError {
    /// The PNG could not be decoded or encoded.
    #[error(transparent)]
    Image(#[from] image::ImageError),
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

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        (x < self.width && y < self.height)
            .then(|| usize::try_from(u64::from(y) * u64::from(self.width) + u64::from(x)).ok())
            .flatten()
    }

    /// Encodes the image as PNG (black on white).
    ///
    /// M1 writes 8-bit grayscale; the 1-bit palette PNG with resolution (FA-OUT-02) follows in M2.
    ///
    /// # Errors
    /// [`PngError`] if encoding fails.
    pub fn to_png(&self) -> Result<Vec<u8>, PngError> {
        let image = GrayImage::from_fn(self.width, self.height, |x, y| {
            Luma([if self.get(x, y) { 0 } else { 255 }])
        });
        let mut bytes = Vec::new();
        image.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
        Ok(bytes)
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
    fn from_png_rejects_garbage() {
        assert!(Bitmap::from_png(b"not a png").is_err());
    }
}
