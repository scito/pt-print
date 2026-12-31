// SPDX-License-Identifier: GPL-3.0-only
//! PNG images (FR-IMG-01…04): loading, optional scaling, conversion to 1 bit.

use std::io::Read;
use std::path::Path;

use image::imageops::{BiLevel, FilterType, dither};
use image::{GrayImage, ImageFormat, Luma, Rgba, RgbaImage};

use crate::bitmap::Bitmap;
use crate::words::words;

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

/// Gray tones of images as a pattern of dots (`--dither[=<pattern>]`, FR-EXT-11, Q-234).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dither {
    /// `--no-dither`: black and white at the threshold.
    #[default]
    Off,
    /// In high resolution pairs of dots along the tape.
    Pairs,
    /// In high resolution every dot: finer, but dark tones close up (device test G3).
    Fine,
}

words!(Dither {
    "pairs" => Pairs,
    "fine" => Fine,
});

/// How an image becomes black and white (FR-IMG-04, FR-EXT-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conversion {
    /// `--image-threshold` in percent.
    pub threshold: u8,
    /// `--dither`: gray tones as a pattern of dots.
    pub dither: Dither,
}

impl Default for Conversion {
    fn default() -> Self {
        Self {
            threshold: DEFAULT_IMAGE_THRESHOLD,
            dither: Dither::Off,
        }
    }
}

/// Largest alpha value of libgd (fully transparent, FR-IMG-04).
const GD_ALPHA_MAX: u32 = 127;

/// Reads image and text files; the path `-` is stdin (FR-IMG-03, FR-TXT-08). Injectable for tests
/// (NFR-14).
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
/// down to that height first (FR-IMG-01…04). The result has `stretch` columns per pixel along the
/// tape (FR-PRN-07).
///
/// # Errors
/// [`ImageError`] if the file is missing, too short, not a PNG or not decodable.
pub fn load(
    source: &mut dyn ImageSource,
    path: &Path,
    scale_to: Option<u32>,
    conversion: Conversion,
    stretch: u32,
) -> Result<Bitmap, ImageError> {
    let image = decode(source, path)?;
    let height = scale_to.map_or(image.height(), |height| height.min(image.height()));
    Ok(at_height(&image, height, conversion, stretch))
}

/// Loads `path`, scales it to exactly `height` (also up, aspect ratio kept) and converts it to
/// 1 bit (FR-MD-05), with `stretch` columns per pixel as [`load`].
///
/// # Errors
/// [`ImageError`] as [`load`].
pub fn load_with_height(
    source: &mut dyn ImageSource,
    path: &Path,
    height: u32,
    conversion: Conversion,
    stretch: u32,
) -> Result<Bitmap, ImageError> {
    let image = decode(source, path)?;
    let height = if height == 0 { image.height() } else { height };
    Ok(at_height(&image, height, conversion, stretch))
}

/// The image scaled to `height` in 1 bit, every column `stretch` times; with [`Dither::Fine`] the
/// pattern and the details of a scaled image use the single columns (FR-PRN-07, FR-EXT-11).
fn at_height(image: &RgbaImage, height: u32, conversion: Conversion, stretch: u32) -> Bitmap {
    let columns = if conversion.dither == Dither::Fine {
        stretch.max(1)
    } else {
        1
    };
    let bitmap = if image.height() != height {
        to_bw(&scale(image, height, columns), conversion)
    } else if columns > 1 {
        let width = image.width().saturating_mul(columns);
        let wide = RgbaImage::from_fn(width, height, |x, y| *image.get_pixel(x / columns, y));
        to_bw(&wide, conversion)
    } else {
        to_bw(image, conversion)
    };
    bitmap.stretch_along(stretch / columns)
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

/// Scales to `height`, keeping the aspect ratio, width at least 1 px (FR-IMG-02, FR-MD-05), with
/// `columns` columns per pixel of this width.
#[allow(clippy::cast_possible_truncation)]
fn scale(image: &RgbaImage, height: u32, columns: u32) -> RgbaImage {
    let width = (u64::from(image.width()) * u64::from(height) / u64::from(image.height())).max(1);
    let width = u32::try_from(width).unwrap_or(u32::MAX);
    let width = width.saturating_mul(columns);
    image::imageops::resize(&on_white(image), width, height, FilterType::Triangle)
}

/// The image blended onto white, so that scaling does not mix the invisible color of transparent
/// pixels into their neighbors (FR-IMG-04). Opaque pixels stay as they are.
fn on_white(image: &RgbaImage) -> RgbaImage {
    let mut image = image.clone();
    for Rgba([r, g, b, a]) in image.pixels_mut() {
        for channel in [r, g, b] {
            *channel = u8::try_from(blended(u32::from(*channel), *a)).unwrap_or(u8::MAX);
        }
        *a = u8::MAX;
    }
    image
}

/// 1-bit conversion with the luminance and alpha rules of libgd (FR-IMG-04): a pixel is black if
/// its luminance is below the threshold, or a pattern of dots shows the gray tones (FR-EXT-11).
pub fn to_bw(image: &RgbaImage, conversion: Conversion) -> Bitmap {
    let threshold = u32::from(conversion.threshold) * 255;
    if conversion.dither != Dither::Off {
        return dithered(image, threshold);
    }
    let mut bitmap = Bitmap::new(image.width(), image.height());
    for (x, y, pixel) in image.enumerate_pixels() {
        bitmap.set(x, y, luminance(pixel.0) * 100 < threshold);
    }
    bitmap
}

/// Luminance 0-255 of a pixel on white (FR-IMG-04).
fn luminance([r, g, b, a]: [u8; 4]) -> u32 {
    let lum = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
    blended(lum, a)
}

/// `value` 0-255 with this alpha on white, as libgd (FR-IMG-04).
fn blended(value: u32, alpha: u8) -> u32 {
    // libgd: 0 = opaque … 127 = transparent
    let gd_alpha = GD_ALPHA_MAX - u32::from(alpha >> 1);
    (value * (GD_ALPHA_MAX - gd_alpha) + 255 * gd_alpha) / GD_ALPHA_MAX
}

/// Floyd–Steinberg after shifting the brightness (FR-EXT-11). `threshold` in 1/100 of a
/// luminance step.
fn dithered(image: &RgbaImage, threshold: u32) -> Bitmap {
    // `imageops::dither` accesses a second column, which an image 1 px wide does not have
    let mut gray = GrayImage::from_pixel(image.width().max(2), image.height(), Luma([255]));
    for (x, y, pixel) in image.enumerate_pixels() {
        let lum = shifted(luminance(pixel.0), threshold);
        gray.put_pixel(x, y, Luma([u8::try_from(lum).unwrap_or(u8::MAX)]));
    }
    dither(&mut gray, &BiLevel);
    let mut bitmap = Bitmap::new(image.width(), image.height());
    for (x, y, _) in image.enumerate_pixels() {
        bitmap.set(x, y, gray.get_pixel(x, y).0 == [0]);
    }
    bitmap
}

/// The luminance with the threshold moved to the middle; black and white stay (FR-EXT-11).
fn shifted(lum: u32, threshold: u32) -> u32 {
    const WHITE: u32 = 255 * 100;
    if lum * 100 < threshold {
        lum * WHITE / (2 * threshold)
    } else if threshold < WHITE {
        255 - (255 - lum) * WHITE / (2 * (WHITE - threshold))
    } else {
        255
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(to_bw(&image, Conversion::default()).to_ascii(), "#..#.\n");
    }

    #[test]
    fn fr_ext_11_threshold() {
        let gray = RgbaImage::from_fn(256, 1, |x, _| {
            let lum = u8::try_from(x).unwrap();
            Rgba([lum, lum, lum, 255])
        });
        let black = |percent| to_bw(&gray, with(percent, false)).count_black();
        // the default is that of libgd: luminance below 128
        assert_eq!(black(DEFAULT_IMAGE_THRESHOLD), 128);
        assert_eq!([1, 25, 75, 99].map(black), [3, 64, 192, 253]);
        // only white stays white
        assert_eq!(black(MAX_IMAGE_THRESHOLD), 255);
        let transparent = RgbaImage::new(3, 1);
        assert_eq!(to_bw(&transparent, with(100, false)).count_black(), 0);
    }

    fn with(threshold: u8, dither: bool) -> Conversion {
        let dither = if dither { Dither::Pairs } else { Dither::Off };
        Conversion { threshold, dither }
    }

    fn gray(lum: u32) -> Rgba<u8> {
        let lum = u8::try_from(lum.min(255)).unwrap();
        Rgba([lum, lum, lum, 255])
    }

    #[test]
    fn fr_ext_11_dither_golden() {
        use crate::testing::assert_golden;
        let ramp = RgbaImage::from_fn(256, 48, |x, _| gray(x));
        // in the place of a photo: a sphere with light from the top left
        let sphere = RgbaImage::from_fn(76, 76, |x, y| {
            let square = |a: u32, center: u32| a.abs_diff(center).pow(2);
            if square(x, 38) + square(y, 38) > 36 * 36 {
                return gray(230);
            }
            gray(255_u32.saturating_sub((square(x, 26) + square(y, 26)) / 9))
        });
        for (name, image) in [("ramp", ramp), ("sphere", sphere)] {
            for percent in [30, 50, 70] {
                let name = format!("fr-ext-11-dither-{name}-{percent}");
                assert_golden(&name, &to_bw(&image, with(percent, true)));
            }
            let fine = Conversion {
                dither: Dither::Fine,
                ..Conversion::default()
            };
            let height = image.height();
            let bitmap = at_height(&image, height, fine, 2);
            assert_golden(&format!("fr-ext-11-dither-{name}-fine"), &bitmap);
            // as long as pairs of dots, and the same in normal resolution (Q-234)
            for height in [height, height / 2] {
                let pairs = |stretch| at_height(&image, height, with(50, true), stretch);
                let fine = |stretch| at_height(&image, height, fine, stretch);
                assert_eq!(fine(1), pairs(1));
                assert_eq!(pairs(2), pairs(1).stretch_along(2));
                assert_eq!(fine(2).width(), pairs(2).width());
                assert_ne!(fine(2), pairs(2));
            }
        }
    }

    #[test]
    fn fr_ext_11_dither_keeps_the_tones() {
        // share of black dots in percent; the threshold is the gray that becomes half black
        for (threshold, lum, black) in [
            (50, 26, 90),
            (50, 128, 50),
            (50, 204, 20),
            (25, 64, 50),
            (75, 191, 50),
            (100, 254, 50),
        ] {
            let image = RgbaImage::from_pixel(100, 100, gray(lum));
            let share = to_bw(&image, with(threshold, true)).count_black() / 100;
            assert!(share.abs_diff(black) <= 2, "{threshold} {lum}: {share}");
        }
    }

    #[test]
    fn fr_ext_11_dither_keeps_black_and_white() {
        let image = RgbaImage::from_fn(9, 7, |x, y| match (x * y + x) % 3 {
            0 => gray(0),
            1 => gray(255),
            _ => Rgba([0, 0, 0, 0]),
        });
        let plain = to_bw(&image, Conversion::default());
        for percent in [1, 50, 99, 100] {
            assert_eq!(to_bw(&image, with(percent, true)), plain, "{percent}");
        }
        // the smallest images
        for (width, height) in [(1, 1), (1, 5), (2, 1), (5, 1)] {
            let image = RgbaImage::from_pixel(width, height, gray(0));
            let bitmap = to_bw(&image, with(50, true));
            assert_eq!((bitmap.width(), bitmap.height()), (width, height));
            assert_eq!(bitmap, to_bw(&image, Conversion::default()));
        }
    }

    /// The invisible color of transparent pixels does not reach the edges of a scaled image.
    #[test]
    fn fr_img_04_scaling_blends_onto_white_first() {
        for color in [[255, 255, 255], [255, 255, 0]] {
            let [r, g, b] = color;
            let square = |background: Rgba<u8>| {
                RgbaImage::from_fn(400, 400, |x, y| {
                    let inside = (101..299).contains(&x) && (101..299).contains(&y);
                    if inside {
                        Rgba([r, g, b, 255])
                    } else {
                        background
                    }
                })
            };
            let transparent = square(Rgba([0, 0, 0, 0]));
            let white = square(Rgba([255; 4]));
            for conversion in [with(50, true), with(76, false), with(100, false)] {
                let scaled = |image| at_height(image, 76, conversion, 1);
                assert_eq!(
                    scaled(&transparent),
                    scaled(&white),
                    "{color:?} {conversion:?}"
                );
            }
        }
    }

    #[test]
    fn fr_img_03_signature_and_length() {
        let valid = png(&RgbaImage::new(2, 2));
        assert!(
            load(
                &mut Memory(valid.clone()),
                Path::new("a.png"),
                None,
                Conversion::default(),
                1
            )
            .is_ok()
        );
        assert_eq!(
            load(
                &mut Memory(b"GIF89a....".to_vec()),
                Path::new("a"),
                None,
                Conversion::default(),
                1
            ),
            Err(ImageError)
        );
        assert_eq!(
            load(
                &mut Memory(valid[..8].to_vec()),
                Path::new("a"),
                None,
                Conversion::default(),
                1
            ),
            Err(ImageError)
        );
        assert_eq!(
            load(
                &mut FileImageSource::new(std::io::empty()),
                Path::new("/no/such.png"),
                None,
                Conversion::default(),
                1
            ),
            Err(ImageError)
        );
    }

    #[test]
    fn fr_img_03_stdin() {
        let bytes = png(&RgbaImage::from_pixel(3, 2, Rgba([0, 0, 0, 255])));
        let mut source = FileImageSource::new(std::io::Cursor::new(bytes));
        let bitmap = load(&mut source, Path::new("-"), None, Conversion::default(), 1).unwrap();
        assert_eq!(bitmap.count_black(), 6);
    }

    #[test]
    fn fr_img_02_scales_only_down() {
        let tall = png(&RgbaImage::from_pixel(10, 100, Rgba([0, 0, 0, 255])));
        let scaled = load(
            &mut Memory(tall.clone()),
            Path::new("a"),
            Some(50),
            Conversion::default(),
            1,
        )
        .unwrap();
        assert_eq!((scaled.width(), scaled.height()), (5, 50));
        let thin = png(&RgbaImage::from_pixel(1, 100, Rgba([0, 0, 0, 255])));
        let scaled = load(
            &mut Memory(thin),
            Path::new("a"),
            Some(10),
            Conversion::default(),
            1,
        )
        .unwrap();
        assert_eq!((scaled.width(), scaled.height()), (1, 10));
        let small = load(
            &mut Memory(tall),
            Path::new("a"),
            Some(200),
            Conversion::default(),
            1,
        )
        .unwrap();
        assert_eq!(small.height(), 100);
    }

    #[test]
    fn fr_md_05_scaled_to_height_up_and_down() {
        let image = png(&RgbaImage::from_pixel(10, 20, Rgba([0, 0, 0, 255])));
        let up = load_with_height(
            &mut Memory(image.clone()),
            Path::new("a"),
            40,
            Conversion::default(),
            1,
        )
        .unwrap();
        assert_eq!((up.width(), up.height()), (20, 40));
        let down = load_with_height(
            &mut Memory(image),
            Path::new("a"),
            10,
            Conversion::default(),
            1,
        )
        .unwrap();
        assert_eq!((down.width(), down.height()), (5, 10));
    }
}
