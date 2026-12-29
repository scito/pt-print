// SPDX-License-Identifier: GPL-3.0-only
//! PNG images (FR-IMG-01…04): loading, optional scaling, conversion to 1 bit.

use std::io::Read;
use std::path::Path;

use image::imageops::FilterType;
use image::{ImageFormat, RgbaImage};

use crate::bitmap::Bitmap;

/// PNG signature (FR-IMG-03).
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Whether `bytes` start with the PNG signature (FR-IMG-03, FR-CLI-01).
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(PNG_SIGNATURE)
}

/// Smallest accepted file size in bytes (FR-IMG-03).
const MIN_FILE_LEN: usize = 10;

/// Default of `--image-threshold`: luminance in percent of white below which a pixel is black; the
/// same as 128 of 255 (FR-IMG-04, FR-EXT-11).
pub const DEFAULT_IMAGE_THRESHOLD: u8 = 50;

/// Largest `--image-threshold`: everything but white is black (FR-EXT-11).
pub const MAX_IMAGE_THRESHOLD: u8 = 100;

/// Largest alpha value of libgd (fully transparent, FR-IMG-04).
const GD_ALPHA_MAX: u32 = 127;

/// Reads image and text files; the path `-` is stdin (FR-IMG-03, FR-TXT-08). Injectable for tests (NFR-14).
pub trait ImageSource {
    /// The bytes of `path`.
    ///
    /// # Errors
    /// Any I/O error.
    fn read(&mut self, path: &Path) -> std::io::Result<Vec<u8>>;
}

/// Reads files from the file system and `-` from the given stdin.
#[derive(Debug)]
pub struct FileImageSource<R> {
    stdin: R,
}

impl<R: Read> FileImageSource<R> {
    /// Uses `stdin` for the path `-`.
    pub fn new(stdin: R) -> Self {
        Self { stdin }
    }
}

impl<R: Read> ImageSource for FileImageSource<R> {
    fn read(&mut self, path: &Path) -> std::io::Result<Vec<u8>> {
        if path == Path::new("-") {
            let mut bytes = Vec::new();
            self.stdin.read_to_end(&mut bytes)?;
            Ok(bytes)
        } else {
            std::fs::read(path)
        }
    }
}

/// Image could not be loaded (FR-IMG-03).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("failed to load image file")]
pub struct ImageError;

/// Loads `path` and converts it to 1 bit; with `scale_to` an image higher than that is scaled
/// down to that height first (FR-IMG-01…04). `threshold`: `--image-threshold` in percent.
///
/// # Errors
/// [`ImageError`] if the file is missing, too short, not a PNG or not decodable.
pub fn load(
    source: &mut dyn ImageSource,
    path: &Path,
    scale_to: Option<u32>,
    threshold: u8,
) -> Result<Bitmap, ImageError> {
    let image = decode(source, path)?;
    let image = match scale_to {
        Some(height) if image.height() > height => scale(&image, height),
        _ => image,
    };
    Ok(to_bw(&image, threshold))
}

/// Loads `path`, scales it to exactly `height` (also up, aspect ratio kept) and converts it to
/// 1 bit (FR-MD-05).
///
/// # Errors
/// [`ImageError`] as [`load`].
pub fn load_with_height(
    source: &mut dyn ImageSource,
    path: &Path,
    height: u32,
    threshold: u8,
) -> Result<Bitmap, ImageError> {
    let image = decode(source, path)?;
    let image = if image.height() == height || height == 0 {
        image
    } else {
        scale(&image, height)
    };
    Ok(to_bw(&image, threshold))
}

fn decode(source: &mut dyn ImageSource, path: &Path) -> Result<RgbaImage, ImageError> {
    let bytes = source.read(path).map_err(|_| ImageError)?;
    // stdin is read without format check (FR-IMG-03)
    if path != Path::new("-") && (bytes.len() < MIN_FILE_LEN || !is_png(&bytes)) {
        return Err(ImageError);
    }
    Ok(
        image::load_from_memory_with_format(&bytes, ImageFormat::Png)
            .map_err(|_| ImageError)?
            .to_rgba8(),
    )
}

/// Scales to `height`, keeping the aspect ratio, width at least 1 px (FR-IMG-02, FR-MD-05).
#[allow(clippy::cast_possible_truncation)]
fn scale(image: &RgbaImage, height: u32) -> RgbaImage {
    let width = (u64::from(image.width()) * u64::from(height) / u64::from(image.height())).max(1);
    let width = u32::try_from(width).unwrap_or(u32::MAX);
    image::imageops::resize(image, width, height, FilterType::Triangle)
}

/// 1-bit conversion with the luminance and alpha rules of libgd (FR-IMG-04); a pixel is black if
/// its luminance is below `threshold` percent of white (FR-EXT-11).
pub fn to_bw(image: &RgbaImage, threshold: u8) -> Bitmap {
    let threshold = u32::from(threshold) * 255;
    let mut bitmap = Bitmap::new(image.width(), image.height());
    for (x, y, pixel) in image.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        // libgd: 0 = opaque … 127 = transparent
        let gd_alpha = GD_ALPHA_MAX - u32::from(a >> 1);
        let lum = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
        let lum = (lum * (GD_ALPHA_MAX - gd_alpha) + 255 * gd_alpha) / GD_ALPHA_MAX;
        bitmap.set(x, y, lum * 100 < threshold);
    }
    bitmap
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    struct Memory(Vec<u8>);

    impl ImageSource for Memory {
        fn read(&mut self, _: &Path) -> std::io::Result<Vec<u8>> {
            Ok(self.0.clone())
        }
    }

    fn png(image: &RgbaImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn fr_img_04_luminance_and_alpha() {
        let image = RgbaImage::from_fn(5, 1, |x, _| match x {
            0 => Rgba([0, 0, 0, 255]),       // black
            1 => Rgba([255, 255, 255, 255]), // white
            2 => Rgba([0, 0, 0, 0]),         // transparent -> white
            3 => Rgba([127, 127, 127, 255]), // lum 127 -> black
            _ => Rgba([0, 0, 0, 100]),       // mostly transparent -> white
        });
        assert_eq!(to_bw(&image, 50).to_ascii(), "#..#.\n");
    }

    #[test]
    fn fr_ext_11_threshold() {
        let gray = RgbaImage::from_fn(256, 1, |x, _| {
            let lum = u8::try_from(x).unwrap();
            Rgba([lum, lum, lum, 255])
        });
        let black = |percent| to_bw(&gray, percent).count_black();
        // the default is that of libgd: luminance below 128
        assert_eq!(black(DEFAULT_IMAGE_THRESHOLD), 128);
        assert_eq!([1, 25, 75, 99].map(black), [3, 64, 192, 253]);
        // only white stays white
        assert_eq!(black(MAX_IMAGE_THRESHOLD), 255);
        let transparent = RgbaImage::new(3, 1);
        assert_eq!(to_bw(&transparent, 100).count_black(), 0);
    }

    #[test]
    fn fr_img_03_signature_and_length() {
        let valid = png(&RgbaImage::new(2, 2));
        assert!(load(&mut Memory(valid.clone()), Path::new("a.png"), None, 50).is_ok());
        assert_eq!(
            load(
                &mut Memory(b"GIF89a....".to_vec()),
                Path::new("a"),
                None,
                50
            ),
            Err(ImageError)
        );
        assert_eq!(
            load(&mut Memory(valid[..8].to_vec()), Path::new("a"), None, 50),
            Err(ImageError)
        );
        assert_eq!(
            load(
                &mut FileImageSource::new(std::io::empty()),
                Path::new("/no/such.png"),
                None,
                50
            ),
            Err(ImageError)
        );
    }

    #[test]
    fn fr_img_03_stdin() {
        let bytes = png(&RgbaImage::from_pixel(3, 2, Rgba([0, 0, 0, 255])));
        let mut source = FileImageSource::new(std::io::Cursor::new(bytes));
        let bitmap = load(&mut source, Path::new("-"), None, 50).unwrap();
        assert_eq!(bitmap.count_black(), 6);
    }

    #[test]
    fn fr_img_02_scales_only_down() {
        let tall = png(&RgbaImage::from_pixel(10, 100, Rgba([0, 0, 0, 255])));
        let scaled = load(&mut Memory(tall.clone()), Path::new("a"), Some(50), 50).unwrap();
        assert_eq!((scaled.width(), scaled.height()), (5, 50));
        let thin = png(&RgbaImage::from_pixel(1, 100, Rgba([0, 0, 0, 255])));
        let scaled = load(&mut Memory(thin), Path::new("a"), Some(10), 50).unwrap();
        assert_eq!((scaled.width(), scaled.height()), (1, 10));
        let small = load(&mut Memory(tall), Path::new("a"), Some(200), 50).unwrap();
        assert_eq!(small.height(), 100);
    }

    #[test]
    fn fr_md_05_scaled_to_height_up_and_down() {
        let image = png(&RgbaImage::from_pixel(10, 20, Rgba([0, 0, 0, 255])));
        let up = load_with_height(&mut Memory(image.clone()), Path::new("a"), 40, 50).unwrap();
        assert_eq!((up.width(), up.height()), (20, 40));
        let down = load_with_height(&mut Memory(image), Path::new("a"), 10, 50).unwrap();
        assert_eq!((down.width(), down.height()), (5, 10));
    }
}
