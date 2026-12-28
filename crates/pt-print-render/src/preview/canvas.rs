// SPDX-License-Identifier: GPL-3.0-only
//! A color image with the few shapes and the text the preview needs (FR-PRV-01).

use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Format, Vector};

use crate::bitmap::PngError;
use crate::embedded;

/// A color as red, green, blue.
pub(super) type Color = [u8; 3];

/// Horizontal alignment of a text at its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Anchor {
    Left,
    Middle,
    Right,
}

/// The embedded Roboto, so that the preview looks the same everywhere.
pub(super) struct Fonts {
    regular: Vec<u8>,
    bold: Vec<u8>,
}

/// Size in pixels and weight of a text.
#[derive(Debug, Clone, Copy)]
pub(super) struct Type {
    pub size: f32,
    pub bold: bool,
}

impl Fonts {
    pub fn new() -> Self {
        let font = |weight| embedded::font("roboto", weight, false).unwrap_or_default();
        Self {
            regular: font(400),
            bold: font(700),
        }
    }

    fn face(&self, bold: bool) -> Option<FontRef<'_>> {
        FontRef::from_index(if bold { &self.bold } else { &self.regular }, 0)
    }

    /// Width of `text` in pixels.
    pub fn width(&self, text: &str, style: Type) -> f32 {
        let Some(face) = self.face(style.bold) else {
            return 0.0;
        };
        let metrics = face.glyph_metrics(&[]).scale(style.size);
        text.chars()
            .map(|c| metrics.advance_width(face.charmap().map(c)))
            .sum()
    }
}

/// An RGB image; everything outside it is cut off.
pub(super) struct Canvas {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

/// `value` rounded to a whole pixel.
#[allow(clippy::cast_possible_truncation)] // positions in an image, far below i32::MAX
pub(super) fn round(value: f64) -> i32 {
    value.round() as i32
}

impl Canvas {
    pub fn new(width: i32, height: i32, color: Color) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let pixels = usize::try_from(i64::from(width) * i64::from(height)).unwrap_or(0);
        Self {
            width,
            height,
            data: color.repeat(pixels),
        }
    }

    /// Place of a pixel in `data`.
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        usize::try_from((i64::from(y) * i64::from(self.width) + i64::from(x)) * 3).ok()
    }

    fn pixel(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        let start = self.index(x, y)?;
        self.data.get_mut(start..start + 3)
    }

    /// Fills the columns `x0..x1` of the rows `y0..y1`.
    pub fn fill(&mut self, (x0, x1): (i32, i32), (y0, y1): (i32, i32), color: Color) {
        for y in y0.max(0)..y1.min(self.height) {
            for x in x0.max(0)..x1.min(self.width) {
                if let Some(pixel) = self.pixel(x, y) {
                    pixel.copy_from_slice(&color);
                }
            }
        }
    }

    /// Makes the same area darker by `share` of 255.
    pub fn darken(&mut self, (x0, x1): (i32, i32), (y0, y1): (i32, i32), share: u8) {
        for y in y0..y1 {
            for x in x0..x1 {
                for value in self.pixel(x, y).into_iter().flatten() {
                    *value = value.saturating_sub(share);
                }
            }
        }
    }

    /// Fills the same area with diagonal lines on `ground`.
    pub fn hatch(&mut self, xs: (i32, i32), ys: (i32, i32), ground: Color, line: Color) {
        const DISTANCE: i32 = 18;
        self.fill(xs, ys, ground);
        for y in ys.0.max(0)..ys.1.min(self.height) {
            for x in xs.0.max(0)..xs.1.min(self.width) {
                if (x + y).rem_euclid(DISTANCE) < 2
                    && let Some(pixel) = self.pixel(x, y)
                {
                    pixel.copy_from_slice(&line);
                }
            }
        }
    }

    /// Writes `text` with its capitals centred on the row `y`.
    pub fn text(
        &mut self,
        fonts: &Fonts,
        text: &str,
        (x, y): (i32, i32),
        anchor: Anchor,
        style: Type,
        color: Color,
    ) {
        let Some(face) = fonts.face(style.bold) else {
            return;
        };
        let width = f64::from(fonts.width(text, style));
        let mut pen = f64::from(x)
            - match anchor {
                Anchor::Left => 0.0,
                Anchor::Middle => width / 2.0,
                Anchor::Right => width,
            };
        let capitals = face.metrics(&[]).scale(style.size).cap_height;
        let baseline = y + round(f64::from(capitals) / 2.0);
        let advances = face.glyph_metrics(&[]).scale(style.size);
        let mut context = ScaleContext::new();
        let mut scaler = context.builder(face).size(style.size).hint(false).build();
        for c in text.chars() {
            let glyph = face.charmap().map(c);
            let column = pen.floor();
            #[allow(clippy::cast_possible_truncation)] // a part of a pixel
            let offset = Vector::new((pen - column) as f32, 0.0);
            let image = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(offset)
                .render(&mut scaler, glyph);
            if let Some(image) = image {
                let left = round(column) + image.placement.left;
                let top = baseline - image.placement.top;
                let columns = usize::try_from(image.placement.width).unwrap_or(0).max(1);
                for (y, row) in (top..).zip(image.data.chunks(columns)) {
                    for (x, &alpha) in (left..).zip(row) {
                        self.blend(x, y, color, alpha);
                    }
                }
            }
            pen += f64::from(advances.advance_width(glyph));
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: Color, alpha: u8) {
        let Some(pixel) = self.pixel(x, y) else {
            return;
        };
        for (old, new) in pixel.iter_mut().zip(color) {
            let mixed =
                u32::from(*old) * u32::from(255 - alpha) + u32::from(new) * u32::from(alpha);
            *old = u8::try_from((mixed + 127) / 255).unwrap_or(u8::MAX);
        }
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, PngError> {
        let mut bytes = Vec::new();
        let width = u32::try_from(self.width).unwrap_or(1);
        let height = u32::try_from(self.height).unwrap_or(1);
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.data)?;
        writer.finish()?;
        Ok(bytes)
    }
}
