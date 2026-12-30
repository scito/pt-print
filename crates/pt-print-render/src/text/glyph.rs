// SPDX-License-Identifier: GPL-3.0-only
//! The dots of a glyph: its outline as a mask, also widened (FR-TXT-04).

use skrifa::instance::{Location, Size};
use skrifa::outline::{DrawSettings, HintingInstance, OutlineGlyph, OutlinePen};
use swash::zeno::{Command, Fill, Format, Mask, Placement, Stroke, Transform, Vector};

/// A rasterized glyph: coverage (0–255) per pixel, row by row from the bottom, and its bottom
/// left pixel relative to the glyph origin (y up, as the outline).
pub(super) struct GlyphMask {
    pub(super) left: i32,
    pub(super) bottom: i32,
    pub(super) width: usize,
    pub(super) coverage: Vec<u8>,
}

impl GlyphMask {
    /// `None` for an empty mask.
    pub(super) fn new((coverage, placement): (Vec<u8>, Placement)) -> Option<Self> {
        (placement.width > 0 && placement.height > 0).then_some(Self {
            left: placement.left,
            bottom: placement.top,
            width: placement.width as usize,
            coverage,
        })
    }

    /// Calls `f` with every dot of at least `threshold`, the origin of the glyph at (`x`, `y`).
    pub(super) fn for_each_dot(&self, threshold: u8, x: i32, y: i32, f: &mut impl FnMut(i32, i32)) {
        for (index, &coverage) in self.coverage.iter().enumerate() {
            if coverage < threshold {
                continue;
            }
            let (Ok(column), Ok(row)) = (
                i32::try_from(index % self.width),
                i32::try_from(index / self.width),
            ) else {
                continue;
            };
            f(x + self.left + column, y - (self.bottom + row + 1));
        }
    }
}

/// The outline of a glyph at `px`, hinted if `hinting` is given; `None` if it is empty.
pub(super) fn outline_commands(
    outline: &OutlineGlyph<'_>,
    hinting: Option<&HintingInstance>,
    px: f32,
    location: &Location,
    along: f32,
) -> Option<Vec<Command>> {
    let settings = match hinting {
        Some(instance) => DrawSettings::hinted(instance, false),
        None => DrawSettings::unhinted(Size::new(px), location),
    };
    let mut path = PathPen {
        commands: Vec::new(),
        along,
    };
    (outline.draw(settings, &mut path).is_ok() && !path.commands.is_empty())
        .then_some(path.commands)
}

/// Samples per dot and direction in [`widened`].
const SAMPLES: i32 = 8;

/// The coverage of an outline widened by `by` dots, half of it on each side (FR-TEX-03). The
/// union of the area and of a stroke along its edge has no outline of its own, so it is counted
/// with [`SAMPLES`]² samples per dot.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
pub(super) fn widened(commands: &[Command], by: f32, along: f32) -> Option<GlyphMask> {
    let scale = Transform::scale(SAMPLES as f32 * along, SAMPLES as f32);
    let masks = [
        Mask::new(commands)
            .style(Fill::NonZero)
            .transform(Some(scale))
            .format(Format::Alpha)
            .render(),
        Mask::new(commands)
            .style(Stroke::new(by))
            .transform(Some(scale))
            .format(Format::Alpha)
            .render(),
    ];
    let bounds = masks
        .iter()
        .filter(|(_, p)| p.width > 0 && p.height > 0)
        .map(|(_, p)| {
            (
                p.left.div_euclid(SAMPLES),
                p.top.div_euclid(SAMPLES),
                (p.left + p.width as i32 - 1).div_euclid(SAMPLES) + 1,
                (p.top + p.height as i32 - 1).div_euclid(SAMPLES) + 1,
            )
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
    let (left, bottom, right, top) = bounds;
    let width = (right - left) as usize;
    let samples = SAMPLES as usize;
    let mut black = vec![false; width * (top - bottom) as usize * samples * samples];
    for (coverage, p) in &masks {
        for (index, _) in coverage.iter().enumerate().filter(|(_, c)| **c >= 128) {
            let x = (p.left - left * SAMPLES) as usize + index % p.width as usize;
            let y = (p.top - bottom * SAMPLES) as usize + index / p.width as usize;
            black[y * width * samples + x] = true;
        }
    }
    let mut counts = vec![0usize; width * (top - bottom) as usize];
    for (index, _) in black.iter().enumerate().filter(|(_, b)| **b) {
        let (x, y) = (index % (width * samples), index / (width * samples));
        counts[y / samples * width + x / samples] += 1;
    }
    Some(GlyphMask {
        left,
        bottom,
        width,
        coverage: counts
            .into_iter()
            .map(|count| (count * 255 / (samples * samples)) as u8)
            .collect(),
    })
}

/// Collects an outline as a `zeno` path, x stretched along the tape (FR-PRN-07). y stays up: with
/// the orientation of the font the coverage is the one of `FreeType` (libgd, FR-TXT-06).
struct PathPen {
    commands: Vec<Command>,
    along: f32,
}

impl PathPen {
    fn point(&self, x: f32, y: f32) -> Vector {
        Vector::new(x * self.along, y)
    }
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        let to = self.point(x, y);
        self.commands.push(Command::MoveTo(to));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.point(x, y);
        self.commands.push(Command::LineTo(to));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (control, to) = (self.point(cx0, cy0), self.point(x, y));
        self.commands.push(Command::QuadTo(control, to));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (first, second, to) = (self.point(cx0, cy0), self.point(cx1, cy1), self.point(x, y));
        self.commands.push(Command::CurveTo(first, second, to));
    }

    fn close(&mut self) {
        self.commands.push(Command::Close);
    }
}
