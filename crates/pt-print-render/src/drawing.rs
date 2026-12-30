// SPDX-License-Identifier: GPL-3.0-only
//! Drawings from SVG path data, `--draw-svg-path` (FR-EXT-06): the path is read by `zeno`, scaled
//! to the height of the tape and stroked or filled without antialiasing.

use swash::zeno::{Command, PathData as _, Vector, validate_svg};

use crate::bitmap::Bitmap;
use crate::compose::tolerated;
use crate::contents::Side;
use crate::length::{Length, MM_PER_INCH};
use crate::numeric::round_u32;
use crate::resolution::Resolution;

/// Width of the stroke without `--draw-stroke` (Q-173 (1)).
const DEFAULT_STROKE: Length = Length::Px(2);

/// Longest drawing: the maximum label length on tape (FR-PRN-06).
const MAX_LENGTH_MM: f64 = 1000.0;

/// How far a path may lie outside its area, as a part of the height of the area: rounding, and
/// arcs, which `zeno` turns into curves that are up to 0.03 % of the radius too large.
const TOLERANCE: f64 = 1e-3;

/// Dots around the segment up to which `-f` clips; beyond them the numbers are not precise enough
/// for a dot.
const MAX_OUTSIDE: f64 = 100_000.0;

/// Longest line in dots: a stroke tests all dots of the rectangle around a line, which is small for
/// short lines.
const MAX_LINE: f32 = 1000.0;

/// Largest distance between a curve and its lines in dots.
const FLATNESS: f32 = 0.05;

/// Lines per curve when measuring a path: the error is below [`TOLERANCE`].
const MEASURE_STEPS: u16 = 64;

/// `--draw-viewbox`: the area of a drawing in the coordinates of its path, as `viewBox` in SVG
/// (FR-EXT-06, Q-172 (3)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    min_x: f32,
    min_y: f32,
    width: f32,
    height: f32,
}

// All numbers are finite, so that a value always equals itself.
impl Eq for ViewBox {}

impl ViewBox {
    /// Parses `<min-x> <min-y> <width> <height>`, separated by spaces or commas as in SVG; finite
    /// numbers, width and height greater than 0.
    ///
    /// ```
    /// use pt_print_render::ViewBox;
    ///
    /// assert!(ViewBox::parse("0 0 32 24").is_some());
    /// assert_eq!(ViewBox::parse("0,0, 32,24"), ViewBox::parse("0 0 32 24"));
    /// assert_eq!(ViewBox::parse("0 0 0 24"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = Vec::with_capacity(4);
        for part in text.trim().split(',') {
            let before = numbers.len();
            for number in part.split_whitespace() {
                numbers.push(number.parse::<f32>().ok().filter(|n| n.is_finite())?);
            }
            // two commas in a row, or one at an end
            if numbers.len() == before {
                return None;
            }
        }
        match numbers[..] {
            [min_x, min_y, width, height] if width > 0.0 && height > 0.0 => Some(Self {
                min_x,
                min_y,
                width,
                height,
            }),
            _ => None,
        }
    }
}

/// Whether `stroke` is a valid `--draw-stroke`: 0.1–10 mm or 1–100 px (Q-176 (3)).
pub fn draw_stroke_in_range(stroke: Length) -> bool {
    stroke.within(&(10..=1000), &(1..=100))
}

/// Errors of a drawing (FR-EXT-06, Q-176 (8)); each names the path data as given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DrawError {
    /// `zeno` rejects the path data.
    #[error("invalid SVG path data at character {position}: '{data}'")]
    Invalid {
        /// The first invalid character, counted from 1.
        position: usize,
        /// The path data.
        data: String,
    },
    /// The path has no line or area that sets a dot.
    #[error("SVG path draws nothing: '{0}'")]
    Nothing(String),
    /// A path without height and without `--draw-viewbox`, so that nothing gives the scale.
    #[error("SVG path has no height, use --draw-viewbox: '{0}'")]
    NoHeight(String),
    /// Parts of the path lie outside `--draw-viewbox`; with `-f` a warning (FR-CLI-14).
    #[error("SVG path exceeds the area of --draw-viewbox: '{0}'")]
    Outside(String),
    /// The drawing is longer than a label can be (FR-PRN-06).
    #[error("SVG path is too long: {length} mm, the maximum is 1000 mm: '{data}'")]
    TooLong {
        /// The length on the tape in mm.
        length: String,
        /// The path data.
        data: String,
    },
    /// The stroke leaves no dot for the drawing.
    #[error("--draw-stroke of {stroke} px leaves no dot on a height of {space} px")]
    StrokeTooThick {
        /// The width of the stroke in px.
        stroke: u32,
        /// The height available in px.
        space: u32,
    },
}

/// The settings of a drawing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrawStyle {
    /// `--draw-viewbox`; `None`: the bounding box of the path.
    pub viewbox: Option<ViewBox>,
    /// `--draw-stroke`; `None`: 2 px.
    pub stroke: Option<Length>,
    /// `--draw-fill`: the area without a stroke (Q-176 (1)).
    pub fill: bool,
    /// Render resolution.
    pub resolution: Resolution,
    /// `-f`: clip a path outside its area.
    pub force: bool,
}

/// A rectangle in the coordinates of the path.
#[derive(Debug, Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Rect {
    fn height(self) -> f64 {
        self.bottom - self.top
    }
}

impl From<ViewBox> for Rect {
    fn from(area: ViewBox) -> Self {
        let (left, top) = (f64::from(area.min_x), f64::from(area.min_y));
        Self {
            left,
            top,
            right: left + f64::from(area.width),
            bottom: top + f64::from(area.height),
        }
    }
}

/// Draws the path data `data` over a height of `space` dots; the second value names the sides where
/// the path was clipped (`-f`).
///
/// # Errors
/// [`DrawError`] for path data that is invalid, draws nothing or does not fit.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub(crate) fn render_path(
    data: &str,
    space: u32,
    style: &DrawStyle,
) -> Result<(Bitmap, Vec<Side>), DrawError> {
    validate_svg(data).map_err(|at| DrawError::Invalid {
        position: data.char_indices().take_while(|(i, _)| *i < at).count() + 1,
        data: data.to_owned(),
    })?;
    let commands: Vec<Command> = data.commands().collect();
    let extent = extent(&commands).ok_or_else(|| DrawError::Nothing(data.to_owned()))?;
    let area = match style.viewbox {
        Some(area) => Rect::from(area),
        None if extent.height() > 0.0 => extent,
        None => return Err(DrawError::NoHeight(data.to_owned())),
    };
    let tolerance = area.height() * TOLERANCE;
    let outside: Vec<Side> = [
        (Side::Top, extent.top < area.top - tolerance),
        (Side::Bottom, extent.bottom > area.bottom + tolerance),
        (Side::Start, extent.left < area.left - tolerance),
        (Side::End, extent.right > area.right + tolerance),
    ]
    .into_iter()
    .filter_map(|(side, outside)| outside.then_some(side))
    .collect();
    if !outside.is_empty() {
        tolerated(DrawError::Outside(data.to_owned()), style.force)?;
    }

    // The area is smaller by the stroke, so that a line on its edge is drawn completely.
    let stroke = if style.fill {
        0
    } else {
        let across = style.resolution.across;
        style.stroke.unwrap_or(DEFAULT_STROKE).to_px(across).max(1)
    };
    let inner = space
        .checked_sub(stroke)
        .filter(|inner| *inner > 0)
        .ok_or(DrawError::StrokeTooThick { stroke, space })?;
    let scale = f64::from(inner) / area.height();
    let along = style.resolution.stretch();
    let length = (area.right - area.left) * scale * f64::from(along) + f64::from(stroke * along);
    let length_mm = length / f64::from(style.resolution.along.max(1)) * MM_PER_INCH;
    // also if the numbers are too extreme for a scale
    if length_mm.is_nan() || length_mm > MAX_LENGTH_MM {
        return Err(DrawError::TooLong {
            length: format!("{length_mm:.1}"),
            data: data.to_owned(),
        });
    }
    let reach = MAX_OUTSIDE / scale;
    if extent.left < area.left - reach
        || extent.top < area.top - reach
        || extent.right > area.right + reach
        || extent.bottom > area.bottom + reach
    {
        return Err(DrawError::Outside(data.to_owned()));
    }

    let half = f64::from(stroke) / 2.0;
    let on_tape = |p: Vector| {
        Vector::new(
            ((f64::from(p.x) - area.left) * scale + half) as f32,
            ((f64::from(p.y) - area.top) * scale + half) as f32,
        )
    };
    let path: Vec<Command> = map_points(&commands, on_tape);
    // Rounded, so that the last column is never empty; a line on the edge loses at most half a dot.
    let width = round_u32(length).max(1);
    let lines = flatten(&path, along as f32);
    let bitmap = if style.fill {
        fill(&closed(&lines), along, width, space)
    } else {
        draw_lines(&lines, half as f32, along, width, space)
    };
    if bitmap.count_black() == 0 {
        return Err(DrawError::Nothing(data.to_owned()));
    }
    Ok((bitmap, outside))
}

/// The path with every subpath closed, as SVG fills it.
fn closed(lines: &[Command]) -> Vec<Command> {
    let mut closed = Vec::with_capacity(lines.len() + 1);
    for line in lines {
        if matches!(line, Command::MoveTo(_)) && !closed.is_empty() {
            closed.push(Command::Close);
        }
        closed.push(*line);
    }
    closed.push(Command::Close);
    closed
}

/// The dots of the area of a closed path (non-zero rule): those whose middle lies inside; what lies outside
/// the image is cut off. The rasterizer of `zeno` is not used: its products of 32 bits overflow
/// with long lines, and with lines far outside the image (`-f`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn fill(lines: &[Command], along: u32, width: u32, height: u32) -> Bitmap {
    // where the outline crosses the middle of each row, and in which direction
    let mut crossings: Vec<Vec<(f32, i32)>> = vec![Vec::new(); height as usize];
    let middle = |y: usize| y as f32 + 0.5;
    for_each_piece(lines, |piece, _| {
        let (from, to) = (piece.at(0.0), piece.at(1.0));
        let (top, bottom, direction) = if from.y < to.y {
            (from, to, 1)
        } else {
            (to, from, -1)
        };
        // `as` limits the number to the image
        let first = (top.y - 1.0) as usize;
        for (y, row) in crossings.iter_mut().enumerate().skip(first) {
            if middle(y) >= bottom.y {
                break;
            }
            if middle(y) >= top.y {
                let part = (middle(y) - top.y) / (bottom.y - top.y);
                row.push((top.x + (bottom.x - top.x) * part, direction));
            }
        }
    });
    let mut bitmap = Bitmap::new(width, height);
    for (y, row) in (0..height).zip(&mut crossings) {
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        for ends in row.windows(2) {
            let [(left, direction), (right, _)] = *ends else {
                continue;
            };
            winding += direction;
            if winding != 0 {
                let column = |x: f32| (x * along as f32 - 0.5).ceil() as u32;
                for x in column(left)..column(right).min(width) {
                    bitmap.set(x, y, true);
                }
            }
        }
    }
    bitmap
}

/// The dots of a stroke with round joins and caps: those whose middle is at most `half` away from
/// a line. For a straight edge this is a coverage of 50 %. The stroke of `zeno` is not used: it
/// has holes where lines lie on top of each other and invalid points for a curve whose control
/// point is one of its ends.
///
/// Distances count in dots across the tape, so that the stroke is equally thick in both
/// directions in high resolution (FR-PRN-07).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn draw_lines(lines: &[Command], half: f32, along: u32, width: u32, height: u32) -> Bitmap {
    let mut bitmap = Bitmap::new(width, height);
    let along = along as f32;
    // with rounding, so that a line between two rows does not disappear
    let reach = half + 1e-3;
    for_each_piece(lines, |piece, _| {
        let (from, to) = (piece.at(0.0), piece.at(1.0));
        let line = to - from;
        let square = line.dot(line);
        // `as` limits the numbers to the image
        let range = |a: f32, b: f32, scale: f32, size: u32| {
            let first = ((a.min(b) - reach) * scale - 1.0).floor() as u32;
            let last = ((a.max(b) + reach) * scale + 1.0).ceil() as u32;
            first..last.min(size)
        };
        for y in range(from.y, to.y, 1.0, height) {
            for x in range(from.x, to.x, along, width) {
                let dot = Vector::new((x as f32 + 0.5) / along, y as f32 + 0.5) - from;
                let part = if square > 0.0 {
                    (dot.dot(line) / square).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let distance = dot - line * part;
                if distance.dot(distance) <= reach * reach {
                    bitmap.set(x, y, true);
                }
            }
        }
    });
    bitmap
}

/// The outline with every point replaced by `map`.
pub(crate) fn map_points(commands: &[Command], map: impl Fn(Vector) -> Vector) -> Vec<Command> {
    let mapped = |command: &Command| match *command {
        Command::MoveTo(p) => Command::MoveTo(map(p)),
        Command::LineTo(p) => Command::LineTo(map(p)),
        Command::QuadTo(c, p) => Command::QuadTo(map(c), map(p)),
        Command::CurveTo(c1, c2, p) => Command::CurveTo(map(c1), map(c2), map(p)),
        Command::Close => Command::Close,
    };
    commands.iter().map(mapped).collect()
}

/// A line or curve with its points.
#[derive(Clone, Copy)]
enum Piece {
    Line(Vector, Vector),
    Quad(Vector, Vector, Vector),
    Cubic(Vector, Vector, Vector, Vector),
}

impl Piece {
    /// The point at `t` from 0 to 1.
    fn at(self, t: f32) -> Vector {
        let mix = |a: Vector, b: Vector| a * (1.0 - t) + b * t;
        match self {
            Self::Line(from, to) => mix(from, to),
            Self::Quad(from, control, to) => mix(mix(from, control), mix(control, to)),
            Self::Cubic(from, first, second, to) => {
                let middle = mix(first, second);
                mix(mix(mix(from, first), middle), mix(middle, mix(second, to)))
            }
        }
    }

    /// Lines needed so that none is longer than [`MAX_LINE`] and none is farther than
    /// [`FLATNESS`] from the curve, with x stretched by `along`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn steps(self, along: f32) -> u16 {
        let size = |v: Vector| (v.x.abs() * along).max(v.y.abs());
        let bend = |a: Vector, b: Vector, c: Vector| size(a - b * 2.0 + c);
        // the distance of a chord is at most an eighth of the second derivative
        let (reach, second) = match self {
            Self::Line(a, b) => (size(b - a), 0.0),
            Self::Quad(a, c, b) => (size(c - a) + size(b - c), 2.0 * bend(a, c, b)),
            Self::Cubic(a, c, d, b) => (
                size(c - a) + size(d - c) + size(b - d),
                6.0 * bend(a, c, d).max(bend(c, d, b)),
            ),
        };
        let steps = (reach / MAX_LINE).max((second / (8.0 * FLATNESS)).sqrt());
        // `as` limits the number to the range of the type
        steps.ceil().max(1.0) as u16
    }
}

/// Calls `f` with each line or curve of the path, also with the lines that close a subpath, and
/// whether it starts a subpath.
fn for_each_piece(commands: &[Command], mut f: impl FnMut(Piece, bool)) {
    let (mut start, mut current) = (Vector::ZERO, Vector::ZERO);
    let mut first = true;
    for command in commands {
        let (piece, to) = match *command {
            Command::MoveTo(p) => {
                (start, current, first) = (p, p, true);
                continue;
            }
            Command::LineTo(p) => (Piece::Line(current, p), p),
            Command::QuadTo(c, p) => (Piece::Quad(current, c, p), p),
            Command::CurveTo(c, d, p) => (Piece::Cubic(current, c, d, p), p),
            Command::Close => (Piece::Line(current, start), start),
        };
        f(piece, first);
        current = to;
        first = matches!(command, Command::Close);
    }
}

/// The bounding box of what the path draws, not of its control points; `None` if it draws nothing
/// or its numbers are not finite.
fn extent(commands: &[Command]) -> Option<Rect> {
    let mut extent: Option<Rect> = None;
    let mut finite = true;
    for_each_piece(commands, |piece, _| {
        for step in 0..=MEASURE_STEPS {
            let point = piece.at(f32::from(step) / f32::from(MEASURE_STEPS));
            let (x, y) = (f64::from(point.x), f64::from(point.y));
            finite &= x.is_finite() && y.is_finite();
            let old = extent.unwrap_or(Rect {
                left: x,
                top: y,
                right: x,
                bottom: y,
            });
            extent = Some(Rect {
                left: old.left.min(x),
                top: old.top.min(y),
                right: old.right.max(x),
                bottom: old.bottom.max(y),
            });
        }
    });
    extent.filter(|_| finite)
}

/// The path as short lines; x is stretched by `along` later.
fn flatten(commands: &[Command], along: f32) -> Vec<Command> {
    let mut lines = Vec::new();
    for_each_piece(commands, |piece, first| {
        if first {
            lines.push(Command::MoveTo(piece.at(0.0)));
        }
        let steps = piece.steps(along);
        lines.extend(
            (1..=steps).map(|step| Command::LineTo(piece.at(f32::from(step) / f32::from(steps)))),
        );
    });
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_golden;

    const RESISTOR: &str = "M2 12H8L10 6L14 18L18 6L22 18L24 12H30";

    fn style(viewbox: Option<&str>) -> DrawStyle {
        DrawStyle {
            viewbox: viewbox.map(|text| ViewBox::parse(text).unwrap()),
            stroke: None,
            fill: false,
            resolution: Resolution::square(180),
            force: false,
        }
    }

    fn draw(data: &str, space: u32, style: &DrawStyle) -> Bitmap {
        let (bitmap, clipped) = render_path(data, space, style).unwrap();
        assert_eq!(clipped, []);
        assert_eq!(bitmap.height(), space);
        bitmap
    }

    /// First and last black row and column: top, bottom, left, right.
    fn black(bitmap: &Bitmap) -> (u32, u32, u32, u32) {
        let mut dots = (u32::MAX, 0, u32::MAX, 0);
        for y in 0..bitmap.height() {
            for x in (0..bitmap.width()).filter(|x| bitmap.get(*x, y)) {
                dots = (dots.0.min(y), dots.1.max(y), dots.2.min(x), dots.3.max(x));
            }
        }
        dots
    }

    #[test]
    fn fr_ext_06_viewbox_values() {
        let area = |text| ViewBox::parse(text);
        assert_eq!(area("0 -960 960 960"), area(" 0,-960 , 960\t960 "));
        assert!(area("-.5 1e1 +2 3.25").is_some());
        for invalid in [
            "",
            "none",
            "0 0 24",
            "0 0 24 24 1",
            "0 0 0 24",
            "0 0 24 -1",
            "0 0 inf 24",
            "NaN 0 1 1",
            "0 0 24 24px",
            "0,,0 24 24",
            "0 0 24 24,",
            "0 0 1e99 1",
        ] {
            assert_eq!(area(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn fr_ext_06_stroke_range() {
        for (stroke, valid) in [
            (Length::CentiMm(9), false),
            (Length::CentiMm(10), true),
            (Length::mm(10), true),
            (Length::CentiMm(1001), false),
            (Length::Px(0), false),
            (Length::Px(1), true),
            (Length::Px(100), true),
            (Length::Px(101), false),
        ] {
            assert_eq!(draw_stroke_in_range(stroke), valid, "{stroke}");
        }
    }

    #[test]
    fn fr_ext_06_golden_images() {
        let viewbox = style(Some("0 0 32 24"));
        assert_golden("fr-ext-06-open-line", &draw(RESISTOR, 76, &viewbox));
        assert_golden("fr-ext-06-bounding-box", &draw(RESISTOR, 76, &style(None)));
        let high = DrawStyle {
            resolution: Resolution::high(180),
            ..viewbox
        };
        assert_golden("fr-ext-06-open-line-high", &draw(RESISTOR, 76, &high));
        let closed = "M4 4H28V20H4Z M10 8h12v8h-12z";
        assert_golden("fr-ext-06-closed", &draw(closed, 76, &viewbox));
        let curves = "M2 12C6 0 10 0 14 12S22 24 26 12Q28 4 30 12T31 12";
        assert_golden("fr-ext-06-curves", &draw(curves, 76, &viewbox));
        let circle = "M4 12A8 8 0 0 1 20 12A8 8 0 0 1 4 12ZM22 12a4 8 30 1 0 4-6";
        assert_golden("fr-ext-06-arcs", &draw(circle, 76, &viewbox));
        assert_golden("fr-ext-06-arcs-high", &draw(circle, 76, &high));
        // a hole by the direction of the inner square (non-zero rule)
        let fill = DrawStyle {
            fill: true,
            ..viewbox
        };
        let hole = "M4 4H28V20H4ZM10 8V16H22V8Z";
        assert_golden("fr-ext-06-fill", &draw(hole, 76, &fill));
    }

    #[test]
    fn fr_ext_06_a_line_on_the_edge_is_complete() {
        for px in 1..=9 {
            let style = DrawStyle {
                stroke: Some(Length::Px(px)),
                ..style(Some("0 0 32 24"))
            };
            let frame = draw("M0 0H32V24H0Z", 76, &style);
            assert_eq!(black(&frame), (0, 75, 0, frame.width() - 1), "{px}");
            // equally thick at all four edges, and nothing inside
            let (w, h) = (frame.width(), 76);
            let expected = i64::from(2 * px * w + 2 * px * (h - 2 * px));
            let actual = i64::try_from(frame.count_black()).unwrap();
            // the length is rounded, so one column may differ
            assert!((actual - expected).abs() <= i64::from(h), "{px}: {actual}");
        }
    }

    #[test]
    fn fr_ext_06_a_thin_line_never_disappears() {
        for step in 0..=400u16 {
            let y = f32::from(step) / 400.0 * 24.0;
            let style = DrawStyle {
                stroke: Some(Length::Px(1)),
                ..style(Some("0 0 32 24"))
            };
            for data in [format!("M0 {y}H32"), format!("M32 {y}H0")] {
                let line = draw(&data, 76, &style);
                for x in 1..line.width() - 1 {
                    let dots = (0..76).filter(|y| line.get(x, *y)).count();
                    assert!((1..=2).contains(&dots), "{data} at {x}: {dots}");
                }
            }
        }
    }

    #[test]
    fn fr_ext_06_size() {
        // 32 × 24 on 76 dots with a stroke of 2: scale 74 / 24
        let area = style(Some("0 0 32 24"));
        assert_eq!(draw(RESISTOR, 76, &area).width(), 101);
        assert_eq!(draw("M1 1H2V2", 76, &area).width(), 101);
        // without an area the path fills the height
        assert_eq!(black(&draw(RESISTOR, 76, &style(None))).0, 0);
        // the curve counts, not its control points
        let arch = draw("M0 10C0 0 10 0 10 10", 76, &style(None));
        assert_eq!((black(&arch).0, black(&arch).1), (0, 75));
        // a vertical line has a length: its stroke
        assert_eq!(draw("M5 0V9", 76, &style(None)).width(), 2);
        // y points down
        let top = draw("M0 0H32", 76, &area);
        assert_eq!((black(&top).0, black(&top).1), (0, 1));
    }

    #[test]
    fn fr_ext_06_high_resolution_keeps_the_size() {
        let normal = style(Some("0 0 32 24"));
        let high = DrawStyle {
            resolution: Resolution::high(180),
            ..normal
        };
        let widths = |s: &DrawStyle| draw(RESISTOR, 76, s).width();
        assert!((widths(&normal) * 2).abs_diff(widths(&high)) <= 1);
        // the stroke of a vertical line: 2 dots, 4 raster lines
        let line = |s: &DrawStyle| {
            let line = draw("M12 0V24", 76, s);
            (0..line.width()).filter(|x| line.get(*x, 38)).count()
        };
        assert_eq!((line(&normal), line(&high)), (2, 4));
        // mm count across the tape: 1 mm are 7 dots, also in high resolution
        let thick = DrawStyle {
            stroke: Some(Length::mm(1)),
            ..high
        };
        assert_eq!(line(&thick), 14);
    }

    #[test]
    fn fr_ext_06_errors() {
        let error =
            |data: &str, style: &DrawStyle| render_path(data, 76, style).unwrap_err().to_string();
        let (none, area) = (style(None), style(Some("0 0 32 24")));
        assert_eq!(
            error("M0 0 X5", &none),
            "invalid SVG path data at character 6: 'M0 0 X5'"
        );
        assert_eq!(
            error("ä", &none),
            "invalid SVG path data at character 1: 'ä'"
        );
        for nothing in ["", " ", "M5 5", "M0 0 L"] {
            assert_eq!(
                error(nothing, &none),
                format!("SVG path draws nothing: '{nothing}'")
            );
        }
        assert_eq!(
            error("M0 5H9", &none),
            "SVG path has no height, use --draw-viewbox: 'M0 5H9'"
        );
        for outside in ["M0 5H33", "M-1 5H9", "M5 -1V9", "M5 5V25"] {
            assert_eq!(
                error(outside, &area),
                format!("SVG path exceeds the area of --draw-viewbox: '{outside}'")
            );
        }
        assert_eq!(
            error("M0 0H999V1", &none),
            "SVG path is too long: 10432.1 mm, the maximum is 1000 mm: 'M0 0H999V1'"
        );
        let thick = DrawStyle {
            stroke: Some(Length::Px(76)),
            ..area
        };
        assert_eq!(
            error("M0 5H9", &thick),
            "--draw-stroke of 76 px leaves no dot on a height of 76 px"
        );
        // an open line has no area
        let fill = DrawStyle { fill: true, ..area };
        assert_eq!(error("M0 5H9", &fill), "SVG path draws nothing: 'M0 5H9'");
    }

    #[test]
    fn fr_ext_06_strokes_on_top_of_each_other_have_no_holes() {
        // a path is the union of its lines (the stroke of `zeno` is not)
        for px in 1..=25 {
            let settings = DrawStyle {
                stroke: Some(Length::Px(px)),
                ..style(Some("0 0 32 24"))
            };
            let points = [
                "4 12", "28 12", "4 12", "4 4", "28 20", "4 21", "4 4", "5 4",
            ];
            let whole = draw(&format!("M{}", points.join("L")), 76, &settings);
            let mut union = Bitmap::new(whole.width(), 76);
            for ends in points.windows(2) {
                let line = draw(&format!("M{}L{}", ends[0], ends[1]), 76, &settings);
                for y in 0..76 {
                    for x in (0..line.width()).filter(|x| line.get(*x, y)) {
                        union.set(x, y, true);
                    }
                }
            }
            assert!(whole == union, "{px} px");
        }
    }

    #[test]
    fn fr_ext_06_degenerate_curves() {
        // control points on the ends, for which `zeno` alone makes invalid outlines
        let data = "M0,0q0 0 1 4T0 0 1 L0 0 1 0C0 Z";
        let thick = DrawStyle {
            stroke: Some(Length::Px(17)),
            ..style(None)
        };
        assert!(draw(data, 76, &thick).count_black() > 0);
        let area = style(Some("0 0 32 24"));
        let line = draw("M0 12H32", 76, &area);
        for same in [
            "M0 12Q0 12 32 12",
            "M0 12C0 12 32 12 32 12",
            "M0 12H0H32H32Z",
        ] {
            assert_eq!(draw(same, 76, &area), line, "{same}");
        }
        // a subpath without length is a dot with round caps
        let thick = DrawStyle {
            stroke: Some(Length::Px(10)),
            ..area
        };
        let dot = draw("M16 12Z", 76, &thick);
        assert_eq!((black(&dot).0, black(&dot).1), (33, 42));
    }

    #[test]
    fn fr_ext_06_fill_closes_open_subpaths() {
        let fill = DrawStyle {
            fill: true,
            ..style(Some("0 0 32 24"))
        };
        let expected = draw("M4 4H12V20H4ZM20 4H28V20H20Z", 76, &fill);
        assert_eq!(draw("M4 4H12V20H4M20 4H28V20H20", 76, &fill), expected);
        // 2 squares of 8 × 16 units
        let scale = 76.0 / 24.0;
        let area = f64::from(u32::try_from(expected.count_black()).unwrap());
        assert!((area - 256.0 * scale * scale).abs() < 110.0, "{area}");
    }

    #[test]
    fn fr_ext_06_incomplete_commands_are_left_out() {
        // Q-172 (5): only the check of `zeno`
        let area = style(Some("0 0 32 24"));
        assert_eq!(draw("M0 0H9 L", 76, &area), draw("M0 0H9", 76, &area));
    }

    #[test]
    fn fr_cli_14_force_clips_at_the_area() {
        let force = DrawStyle {
            force: true,
            ..style(Some("0 0 32 24"))
        };
        let (clipped, was_clipped) = render_path("M-50 12H90", 76, &force).unwrap();
        assert_eq!(was_clipped, [Side::Start, Side::End]);
        assert_eq!((clipped.width(), clipped.height()), (101, 76));
        assert_eq!(black(&clipped), (37, 38, 0, 100));
        // a filled area that goes on far beyond the edges
        let fill = DrawStyle {
            fill: true,
            ..force
        };
        let (clipped, _) = render_path("M-9000 6H9000V18H-9000Z", 76, &fill).unwrap();
        assert_eq!(black(&clipped), (19, 56, 0, 100));
        // closed by a line that `zeno` could not draw
        assert!(render_path("M-4000 0 1 23 10000 0", 76, &fill).is_ok());
        // nothing is left, or too far away to clip
        for data in ["M50 50H90", "M0 0H99999999V3"] {
            assert!(render_path(data, 76, &force).is_err(), "{data}");
        }
    }

    proptest::proptest! {
        #[test]
        fn fr_ext_06_no_panic_for_any_text(data: String, fill: bool, force: bool) {
            let style = DrawStyle { fill, force, ..style(Some("0 0 9 9")) };
            let _ = render_path(&data, 76, &style);
        }

        #[test]
        fn fr_ext_06_dots_stay_inside(
            data in "M[0-9]{1,3}[ ,-][0-9]{1,3}([MLHVCSQTAZmlhvcsqtaz]|[ ,.-]|[0-9]{1,6}|0 0 1 ){0,30}",
            area in proptest::option::of("-?[0-9]{1,3} -?[0-9]{1,3} [1-9][0-9]{0,2} [1-9][0-9]{0,2}"),
            stroke in 1u32..=100,
            (fill, force, high) in proptest::prelude::any::<(bool, bool, bool)>(),
        ) {
            let resolution = if high { Resolution::high(180) } else { Resolution::square(180) };
            let style = DrawStyle {
                viewbox: area.as_deref().and_then(ViewBox::parse),
                stroke: Some(Length::Px(stroke)),
                fill,
                resolution,
                force,
            };
            if let Ok((bitmap, clipped)) = render_path(&data, 76, &style) {
                proptest::prop_assert!(bitmap.count_black() > 0);
                proptest::prop_assert_eq!(bitmap.height(), 76);
                proptest::prop_assert!(clipped.is_empty() || (force && style.viewbox.is_some()));
            }
        }
    }
}
