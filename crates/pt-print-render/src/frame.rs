// SPDX-License-Identifier: GPL-3.0-only
//! `--frame`: lines around one or more jobs (FR-OUT-09, M12.7, M12.8, Q-179, Q-183).

use crate::length::Length;
use crate::resolution::Resolution;

/// Thickness of the lines without `--frame-stroke` (Q-179 (4)).
const DEFAULT_STROKE: Length = Length::Px(2);

/// Space between the lines and the content in px across the tape (Q-179 (6)).
const GAP: u32 = 4;

/// Outer radius of rounded corners beyond the thickness of all lines; the corners of the content stay clear of the
/// arc.
const RADIUS: u32 = 10;

/// The style of a frame (`--frame=<style>`, Q-179 (3)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameStyle {
    /// One line, square corners.
    #[default]
    Square,
    /// One line, rounded corners.
    Round,
    /// Two lines.
    Double,
    /// A dashed line.
    Dashed,
    /// Only a line at the top and at the bottom.
    Lines,
    /// A thick line outside, a thin line inside, square corners (Q-183).
    ThickThin,
    /// A thin line outside, a thick line inside, square corners.
    ThinThick,
    /// [`Self::ThickThin`] with rounded corners.
    ThickThinRound,
    /// [`Self::ThinThick`] with rounded corners.
    ThinThickRound,
}

impl FrameStyle {
    /// Parses the name of a style (case-sensitive like `--valign`); `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "square" => Some(Self::Square),
            "round" => Some(Self::Round),
            "double" => Some(Self::Double),
            "dashed" => Some(Self::Dashed),
            "lines" => Some(Self::Lines),
            "thick-thin" => Some(Self::ThickThin),
            "thin-thick" => Some(Self::ThinThick),
            "thick-thin-round" => Some(Self::ThickThinRound),
            "thin-thick-round" => Some(Self::ThinThickRound),
            _ => None,
        }
    }

    /// The lines from the outer edge inwards, each with its start and end in strokes.
    fn bands(self) -> &'static [(u32, u32)] {
        match self {
            Self::Square | Self::Round | Self::Dashed | Self::Lines => &[(0, 1)],
            Self::Double => &[(0, 1), (2, 3)],
            Self::ThickThin | Self::ThickThinRound => &[(0, 2), (3, 4)],
            Self::ThinThick | Self::ThinThickRound => &[(0, 1), (2, 4)],
        }
    }
}

/// A frame at its place across the tape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Frame {
    style: FrameStyle,
    /// Thickness of a line in px across the tape, of the thin one if they differ.
    stroke: u32,
    /// Raster lines along the tape per px across.
    stretch: u32,
    /// First row.
    pub top: u32,
    /// Rows from the first to the last line.
    pub height: u32,
}

/// No space is left inside a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("--frame-stroke of {stroke} px leaves no dot inside a frame of {height} px")]
pub struct FrameTooSmall {
    /// Thickness of a line in px.
    pub stroke: u32,
    /// Height of the frame in px.
    pub height: u32,
}

impl Frame {
    /// A frame of `height` rows from row `top` on.
    ///
    /// # Errors
    /// [`FrameTooSmall`] if no row is left inside.
    pub fn new(
        style: FrameStyle,
        stroke: Option<Length>,
        resolution: Resolution,
        top: u32,
        height: u32,
    ) -> Result<Self, FrameTooSmall> {
        let stroke = stroke
            .unwrap_or(DEFAULT_STROKE)
            .to_px(resolution.across)
            .max(1);
        let frame = Self {
            style,
            stroke,
            stretch: resolution.stretch(),
            top,
            height,
        };
        if frame.inset().saturating_mul(2) >= height {
            return Err(FrameTooSmall { stroke, height });
        }
        Ok(frame)
    }

    /// Rows between the outer edge of the frame and the content.
    pub fn inset(&self) -> u32 {
        self.lines().saturating_add(GAP)
    }

    /// Rows from the outer to the inner edge of the lines.
    pub fn lines(&self) -> u32 {
        let strokes = self.style.bands().last().map_or(0, |&(_, end)| end);
        self.stroke.saturating_mul(strokes)
    }

    /// Whether there are lines before and after the content.
    pub fn has_sides(&self) -> bool {
        self.style != FrameStyle::Lines
    }

    /// Raster lines between the outer edge of the frame and the content along the tape.
    pub fn side(&self) -> u32 {
        if self.has_sides() {
            self.inset().saturating_mul(self.stretch)
        } else {
            0
        }
    }

    /// Calls `dot` with every dot of the lines of a frame `width` raster lines long: the raster
    /// line from its start and the row of the label.
    pub fn draw(&self, width: u32, mut dot: impl FnMut(u32, u32)) {
        for y in 0..self.height {
            for x in (0..width).filter(|&x| self.is_line(x, y, width)) {
                dot(x, self.top + y);
            }
        }
    }

    /// Whether the middle of a dot lies on a line. Lengths in half dots of the finer direction,
    /// so that the middles are whole numbers.
    fn is_line(&self, x: u32, y: u32, width: u32) -> bool {
        let unit = 2 * i64::from(self.stretch);
        let (x, y) = (2 * i64::from(x) + 1, (2 * i64::from(y) + 1) * unit / 2);
        let (width, height) = (2 * i64::from(width), i64::from(self.height) * unit);
        let stroke = i64::from(self.stroke) * unit;
        // distance to the nearest edge along and across the tape
        let (along, across) = (x.min(width - x), y.min(height - y));
        let edge = along.min(across);
        let in_band = |is_in: &dyn Fn(i64, i64) -> bool| {
            let mut bands = self.style.bands().iter();
            bands.any(|&(start, end)| is_in(i64::from(start), i64::from(end)))
        };
        match self.style {
            FrameStyle::Square
            | FrameStyle::Double
            | FrameStyle::ThickThin
            | FrameStyle::ThinThick => {
                in_band(&|start, end| (start * stroke..end * stroke).contains(&edge))
            }
            FrameStyle::Lines => across < stroke,
            FrameStyle::Dashed => {
                (across < stroke && dash(x, width, stroke))
                    || (along < stroke && dash(y, height, stroke))
            }
            FrameStyle::Round | FrameStyle::ThickThinRound | FrameStyle::ThinThickRound => {
                let radius = (i64::from(self.lines().saturating_add(RADIUS)) * unit)
                    .min(width / 2)
                    .min(height / 2);
                if along >= radius || across >= radius {
                    return in_band(&|start, end| (start * stroke..end * stroke).contains(&edge));
                }
                // concentric arcs
                let square = (radius - along).pow(2) + (radius - across).pow(2);
                let arc = |depth: i64| (radius - depth * stroke).max(0).pow(2);
                in_band(&|start, end| square <= arc(start) && square > arc(end))
            }
        }
    }
}

/// Whether `position` on a side of `length` lies on a dash: dashes of 4 strokes, gaps of about 3,
/// a dash at both ends.
fn dash(position: i64, length: i64, stroke: i64) -> bool {
    let (dash, period) = (4 * stroke, 7 * stroke);
    let rest = length - dash;
    // rounded to the nearest number of periods
    let periods = (2 * rest + period) / (2 * period);
    if rest <= 0 || periods < 1 {
        return true;
    }
    // position modulo rest / periods, multiplied by periods; both ends of a dash belong to it, so
    // that the sides are symmetrical
    (position * periods) % rest <= dash * periods
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitmap::Bitmap;

    const STYLES: [&str; 9] = [
        "square",
        "round",
        "double",
        "dashed",
        "lines",
        "thick-thin",
        "thin-thick",
        "thick-thin-round",
        "thin-thick-round",
    ];

    fn frame(style: &str, stroke: u32, resolution: Resolution, height: u32) -> Frame {
        let style = FrameStyle::parse(style).unwrap();
        Frame::new(style, Some(Length::Px(stroke)), resolution, 0, height).unwrap()
    }

    fn draw(frame: &Frame, width: u32) -> Bitmap {
        let mut image = Bitmap::new(width, frame.height);
        frame.draw(width, |x, y| image.set(x, y, true));
        image
    }

    #[test]
    fn fr_out_09_styles() {
        assert_eq!(FrameStyle::parse("Round"), None);
        assert_eq!(FrameStyle::parse(""), None);
        let normal = Resolution::square(180);
        let square = draw(&frame("square", 1, normal, 11), 12);
        assert_eq!(square.count_black(), 2 * 12 + 2 * 9);
        let double = draw(&frame("double", 1, normal, 15), 20);
        let row: String = (0..20)
            .map(|x| if double.get(x, 7) { '#' } else { '.' })
            .collect();
        assert_eq!(row, "#.#..............#.#");
        let lines = draw(&frame("lines", 2, normal, 20), 5);
        assert_eq!(lines.count_black(), 2 * 2 * 5);
        let round = draw(&frame("round", 2, normal, 76), 100);
        assert!(!round.get(0, 0) && !round.get(2, 2) && round.get(50, 0) && round.get(0, 38));
        // closed corners, gaps in between
        let dashed = draw(&frame("dashed", 2, normal, 76), 100);
        assert!(dashed.get(0, 0) && dashed.get(7, 0) && dashed.get(0, 7));
        assert!((0..100).any(|x| !dashed.get(x, 0)));
    }

    /// The thick line is twice as thick as the thin one and the space between them (Q-183).
    #[test]
    fn fr_out_09_thick_and_thin_lines() {
        let normal = Resolution::square(180);
        for (style, stroke, start) in [
            ("thick-thin", 1, "##.#...."),
            ("thin-thick", 1, "#.##...."),
            ("thick-thin", 2, "####..##...."),
            ("thin-thick", 2, "##..####...."),
        ] {
            let square = frame(style, stroke, normal, 76);
            let round = frame(&format!("{style}-round"), stroke, normal, 76);
            assert_eq!(square.lines(), 4 * stroke);
            assert_eq!(square.inset() as usize, start.len());
            assert_eq!(round.inset(), square.inset());
            let (square, round) = (draw(&square, 100), draw(&round, 100));
            for image in [&square, &round] {
                let along: String = (0..4 * stroke + GAP)
                    .map(|x| if image.get(x, 38) { '#' } else { '.' })
                    .collect();
                let across: String = (0..4 * stroke + GAP)
                    .map(|y| if image.get(50, y) { '#' } else { '.' })
                    .collect();
                assert_eq!((along.as_str(), across.as_str()), (start, start), "{style}");
            }
            // only the corners differ, up to the outer radius
            assert!(square.get(0, 0) && !round.get(0, 0));
            let radius = 4 * stroke + RADIUS;
            assert!(
                (radius..100 - radius)
                    .all(|x| (0..76).all(|y| square.get(x, y) == round.get(x, y)))
            );
        }
    }

    /// Every frame is symmetrical, and nothing is drawn where the content goes.
    #[test]
    fn fr_out_09_symmetrical_and_empty_inside() {
        for name in STYLES {
            for resolution in [Resolution::square(180), Resolution::high(180)] {
                for (stroke, height, width) in
                    [(1, 24, 30), (2, 76, 101), (3, 64, 257), (5, 128, 90)]
                {
                    let frame = frame(name, stroke, resolution, height);
                    let image = draw(&frame, width);
                    let case = format!("{name} {stroke} {height} {width} {resolution:?}");
                    assert_eq!(image, image.mirror_along(), "{case}");
                    assert_eq!(image, image.rotate_half(), "{case}");
                    for y in frame.inset()..height - frame.inset() {
                        for x in frame.side()..width.saturating_sub(frame.side()) {
                            assert!(!image.get(x, y), "{case}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn fr_out_09_same_thickness_in_high_resolution() {
        let normal = draw(&frame("square", 2, Resolution::square(180), 40), 50);
        let high = draw(&frame("square", 2, Resolution::high(180), 40), 100);
        assert_eq!(high, normal.stretch_along(2));
    }

    #[test]
    fn fr_out_09_no_space_inside() {
        let new = |stroke, height| {
            let stroke = Some(Length::Px(stroke));
            Frame::new(
                FrameStyle::Square,
                stroke,
                Resolution::square(180),
                0,
                height,
            )
        };
        assert!(new(2, 13).is_ok());
        assert_eq!(
            new(2, 12).unwrap_err().to_string(),
            "--frame-stroke of 2 px leaves no dot inside a frame of 12 px"
        );
    }
}
