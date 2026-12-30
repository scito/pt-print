// SPDX-License-Identifier: GPL-3.0-only
//! The order-dependent settings of a label ([`VerticalSetting`], [`Vertical`]): placement of the
//! lines across the tape (FR-TXT-07, Q-128), limits and layout modes (chapter 5), frame, images and
//! drawings; and the placement of the lines itself.
//!
//! Coordinates are rows across the tape, 0 at the top edge, as in [`crate::text`].

use std::fmt;

use crate::bidi::Direction;
use crate::bitmap::Bitmap;
use crate::drawing::ViewBox;
use crate::font_size::{FontSize, hundredths, hundredths_of_number};
use crate::frame::FrameStyle;
use crate::image::{Conversion, DEFAULT_IMAGE_THRESHOLD, Dither};
use crate::length::{Ends, Length};
use crate::text::{Ligatures, MIN_FONT_SIZE, TextError};

/// `--valign`: where the block goes when space is left over (FR-TXT-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    /// Half of the free space above (default).
    #[default]
    Center,
    /// No free space above.
    Top,
    /// All free space above.
    Bottom,
}

impl VAlign {
    /// Parses `center`, `top`, `bottom` (case-sensitive like `-a`); `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "center" => Some(Self::Center),
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }

    /// The value as given on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    /// Whether the block goes to an edge before the distribution (Q-138).
    fn has_priority(self) -> bool {
        self != Self::Center
    }

    /// Free space above the block when `free` rows are left over.
    fn above(self, free: i64) -> i64 {
        match self {
            Self::Top => 0,
            Self::Center => free / 2,
            Self::Bottom => free,
        }
    }
}

/// `--line-distribution`: how the free space across the tape is distributed (FR-TXT-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineDistribution {
    /// Margins of half a gap (default, the C version).
    #[default]
    Around,
    /// Margins as large as the gaps.
    Evenly,
    /// No margins, all space between the lines.
    Between,
    /// The lines at the baseline distance, the block placed by `--valign`.
    Stack,
}

impl LineDistribution {
    /// Parses `around`, `evenly`, `between`, `stack`; `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "around" => Some(Self::Around),
            "evenly" => Some(Self::Evenly),
            "between" => Some(Self::Between),
            "stack" => Some(Self::Stack),
            _ => None,
        }
    }

    /// The value as given on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Around => "around",
            Self::Evenly => "evenly",
            Self::Between => "between",
            Self::Stack => "stack",
        }
    }
}

/// `--vbox`: the line box for the automatic font size and the position (FR-TXT-07, M11.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VBox {
    /// The inked dots of each line, font size from the measuring texts (default, the C version).
    #[default]
    Ink,
    /// The measuring texts of the lines (FR-TXT-04).
    Measure,
    /// Ascender and descender of the font file.
    Font,
    /// From the top of `H` to the bottom of `z`.
    Cap,
}

impl VBox {
    /// Parses `ink`, `measure`, `font`, `cap`; `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ink" => Some(Self::Ink),
            "measure" => Some(Self::Measure),
            "font" => Some(Self::Font),
            "cap" => Some(Self::Cap),
            _ => None,
        }
    }
}

/// `--line-spacing`: a factor of the font's line spacing in hundredths, 0.5–5 (FR-TXT-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LineSpacing(u32);

impl LineSpacing {
    /// Smallest factor: 0.5.
    pub const MIN: Self = Self(50);
    /// Largest factor: 5.
    pub const MAX: Self = Self(500);

    /// Parses `1`, `1.2` or `0,85`: digits with an optional decimal separator `.` or `,` and up
    /// to two decimal places, 0.5–5.
    ///
    /// ```
    /// use pt_print_render::LineSpacing;
    ///
    /// assert_eq!(LineSpacing::parse("1,25").map(LineSpacing::hundredths), Some(125));
    /// assert_eq!(LineSpacing::parse("0.4"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        hundredths(text).map(Self).filter(|s| s.in_range())
    }

    /// The factor from a number of the configuration file (TOML integer or float).
    pub fn from_number(number: f64) -> Option<Self> {
        hundredths_of_number(number, Self::MAX.0)
            .map(Self)
            .filter(|s| s.in_range())
    }

    /// The factor in hundredths (`1.2` → 120).
    pub const fn hundredths(self) -> u32 {
        self.0
    }

    fn in_range(self) -> bool {
        (Self::MIN..=Self::MAX).contains(&self)
    }
}

impl fmt::Display for LineSpacing {
    /// `1`, `1.2`, `0.85`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, fraction) = (self.0 / 100, self.0 % 100);
        match fraction {
            0 => write!(f, "{whole}"),
            _ if fraction % 10 == 0 => write!(f, "{whole}.{}", fraction / 10),
            _ => write!(f, "{whole}.{fraction:02}"),
        }
    }
}

/// Largest `--line-gap` in hundredths of a millimetre: 20 mm (FR-TXT-07).
const MAX_LINE_GAP_CENTI_MM: u32 = 2000;

/// `--angle`: the angle of `-r` and `--rotate-repeat`, counterclockwise (FR-LAY-06, Q-134).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Angle {
    /// 90° (default): the text reads from bottom to top.
    #[default]
    Quarter,
    /// 180°: upside down.
    Half,
    /// 270° (also `-90`): the text reads from top to bottom.
    ThreeQuarters,
}

impl Angle {
    /// Parses `90`, `180`, `270` and `-90` (= `270`); `None` for anything else (Q-134).
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "90" => Some(Self::Quarter),
            "180" => Some(Self::Half),
            "270" | "-90" => Some(Self::ThreeQuarters),
            _ => None,
        }
    }

    /// The angle in degrees.
    pub fn degrees(self) -> u32 {
        match self {
            Self::Quarter => 90,
            Self::Half => 180,
            Self::ThreeQuarters => 270,
        }
    }
}

/// Range of `--cable-diameter` (FR-LAY-08, Q-130): 1–50 mm in hundredths of a millimetre.
const CABLE_DIAMETER_CENTI_MM: std::ops::RangeInclusive<u32> = 100..=5_000;

/// Range of `--cable-diameter` in px: up to 50 mm at 360 dpi.
const CABLE_DIAMETER_PX: std::ops::RangeInclusive<u32> = 1..=708;

/// Whether `diameter` is a valid `--cable-diameter`: 1–50 mm or 1–708 px (FR-LAY-08).
pub fn cable_diameter_in_range(diameter: Length) -> bool {
    diameter.within(&CABLE_DIAMETER_CENTI_MM, &CABLE_DIAMETER_PX)
}

/// Largest `--line-gap` in px (FR-TXT-07, Q-138 (4)).
const MAX_LINE_GAP_PX: u32 = 300;

/// Whether `gap` is a valid `--line-gap`: 0–20 mm or 0–300 px (FR-TXT-07).
pub fn line_gap_in_range(gap: Length) -> bool {
    gap.within(&(0..=MAX_LINE_GAP_CENTI_MM), &(0..=MAX_LINE_GAP_PX))
}

/// Whether `gap` is a valid `--column-gap`: as `--line-gap` (FR-LAY-09).
pub fn column_gap_in_range(gap: Length) -> bool {
    line_gap_in_range(gap)
}

/// Most characters of `--measure-extra` (Q-141).
const MAX_MEASURE_EXTRA: usize = 100;

/// Whether `extra` is a valid `--measure-extra`: at most 100 characters, no line break (Q-141).
pub fn measure_extra_valid(extra: &str) -> bool {
    extra.chars().count() <= MAX_MEASURE_EXTRA && !extra.contains(['\n', '\r'])
}

/// One of the order-dependent options of the vertical placement (FR-CLI-03, FR-TXT-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalSetting {
    /// `--valign`.
    VAlign(VAlign),
    /// `--line-distribution`.
    Distribution(LineDistribution),
    /// `--line-spacing`; `None` for `normal` (not given, Q-138).
    Spacing(Option<LineSpacing>),
    /// `--line-gap`; `None` for `normal` (not given, Q-138).
    Gap(Option<Length>),
    /// `--vbox` (M11.3).
    VBox(VBox),
    /// `--vmargin` (M11.5, FR-OUT-06): for every job, not only text.
    VMargin(Ends),
    /// `--tight-lines` (`true`) or `--no-tight-lines` (`false`, M11.6).
    TightLines(bool),
    /// `--max-length` (FR-LAY-02, M11.7); `None` for `none`.
    MaxLen(Option<Length>),
    /// `--max-font-size` (FR-LAY-03, M11.7); `None` for `none`.
    MaxFontSize(Option<FontSize>),
    /// `--min-font-size` (FR-LAY-03, M11.7, Q-137).
    MinFontSize(FontSize),
    /// `--fixed-length` (FR-LAY-04, M11.8); `None` for `none`.
    FixedLen(Option<Length>),
    /// `--wrap` (`true`) or `--no-wrap` (`false`, FR-LAY-05, M11.9).
    Wrap(bool),
    /// `-r` (`true`) or `--no-rotate` (`false`, FR-LAY-06, M11.10).
    Rotate(bool),
    /// `--rotate-repeat` (`true`) or `--no-rotate-repeat` (`false`, FR-LAY-07, M11.10).
    RotateRepeat(bool),
    /// `--angle` (FR-LAY-06, M11.10).
    Angle(Angle),
    /// `-F` (`true`) or `--no-flag` (`false`, FR-LAY-08, M11.11).
    Flag(bool),
    /// `--fold-marks` (`true`) or `--no-fold-marks` (`false`, FR-LAY-08, M11.11).
    FoldMarks(bool),
    /// `--cable-diameter` (FR-LAY-08, M11.11); `None` for `none`.
    CableDiameter(Option<Length>),
    /// `--invert` (`true`) or `--no-invert` (`false`, FR-OUT-07, M12.2): for every job but QR
    /// codes and cut marks, not only text.
    Invert(bool),
    /// `--vertical` (`true`) or `--no-vertical` (`false`, FR-LAY-09, M12.4).
    Upright(bool),
    /// `--column-gap` (FR-LAY-09, M12.4); `None` for `normal` (half the font size).
    ColumnGap(Option<Length>),
    /// `--draw-viewbox` (FR-EXT-06, M12.6); `None` for `none` (the bounding box of the path).
    DrawViewBox(Option<ViewBox>),
    /// `--draw-stroke` (FR-EXT-06, M12.6).
    DrawStroke(Length),
    /// `--draw-fill` (`true`) or `--no-draw-fill` (`false`, FR-EXT-06, M12.6).
    DrawFill(bool),
    /// `--image-threshold` in percent (FR-EXT-11).
    ImageThreshold(u8),
    /// `--dither` or `--no-dither` ([`Dither::Off`], FR-EXT-11).
    Dither(Dither),
    /// `--frame` or `--no-frame` (`None`, FR-OUT-09, M12.7): for every job, not only text.
    Frame(Option<FrameStyle>),
    /// `--frame-stroke` (FR-OUT-09, M12.7).
    FrameStroke(Length),
    /// `--ligatures` (FR-TXT-06, M13.8).
    Ligatures(Ligatures),
    /// `--direction` (FR-EXT-18).
    Direction(Direction),
}

impl VerticalSetting {
    /// The long name of the option, for messages (V26).
    pub fn option(&self) -> &'static str {
        match self {
            Self::VAlign(_) => "valign",
            Self::Distribution(_) => "line-distribution",
            Self::Spacing(_) => "line-spacing",
            Self::Gap(_) => "line-gap",
            Self::VBox(_) => "vbox",
            Self::VMargin(_) => "vmargin",
            Self::TightLines(true) => "tight-lines",
            Self::TightLines(false) => "no-tight-lines",
            Self::MaxLen(_) => "max-length",
            Self::MaxFontSize(_) => "max-font-size",
            Self::MinFontSize(_) => "min-font-size",
            Self::FixedLen(_) => "fixed-length",
            Self::Wrap(true) => "wrap",
            Self::Wrap(false) => "no-wrap",
            Self::Rotate(true) => "rotate",
            Self::Rotate(false) => "no-rotate",
            Self::RotateRepeat(true) => "rotate-repeat",
            Self::RotateRepeat(false) => "no-rotate-repeat",
            Self::Angle(_) => "angle",
            Self::Flag(true) => "flag",
            Self::Flag(false) => "no-flag",
            Self::FoldMarks(true) => "fold-marks",
            Self::FoldMarks(false) => "no-fold-marks",
            Self::CableDiameter(_) => "cable-diameter",
            Self::Invert(true) => "invert",
            Self::Invert(false) => "no-invert",
            Self::Upright(true) => "vertical",
            Self::Upright(false) => "no-vertical",
            Self::ColumnGap(_) => "column-gap",
            Self::DrawViewBox(_) => "draw-viewbox",
            Self::DrawStroke(_) => "draw-stroke",
            Self::ImageThreshold(_) => "image-threshold",
            Self::Dither(Dither::Off) => "no-dither",
            Self::Dither(Dither::Pairs | Dither::Fine) => "dither",
            Self::DrawFill(true) => "draw-fill",
            Self::DrawFill(false) => "no-draw-fill",
            Self::Frame(Some(_)) => "frame",
            Self::Frame(None) => "no-frame",
            Self::FrameStroke(_) => "frame-stroke",
            Self::Ligatures(_) => "ligatures",
            Self::Direction(_) => "direction",
        }
    }
}

/// The order-dependent settings in effect for a print command (FR-CLI-03), except the font, its size
/// and `-a`, which are jobs of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Vertical {
    /// `--valign`.
    pub valign: VAlign,
    /// `--line-distribution`.
    pub distribution: LineDistribution,
    /// `--line-spacing`; `None` if not given.
    pub line_spacing: Option<LineSpacing>,
    /// `--line-gap`; `None` if not given.
    pub line_gap: Option<Length>,
    /// `--vbox`.
    pub vbox: VBox,
    /// `--vmargin`: top and bottom margin of every job (FR-OUT-06).
    pub vmargin: Ends,
    /// `--tight-lines` (M11.6, Q-143).
    pub tight_lines: bool,
    /// `--max-length`: the longest a text block may be (FR-LAY-02, M11.7).
    pub max_len: Option<Length>,
    /// `--max-font-size` (FR-LAY-03, M11.7).
    pub max_font_size: Option<FontSize>,
    /// `--min-font-size`; `None` is the default of 4 pt (FR-LAY-03, Q-137).
    pub min_font_size: Option<FontSize>,
    /// `--fixed-length`: the length of the segment of a text block (FR-LAY-04, M11.8).
    pub fixed_len: Option<Length>,
    /// `-W`: wrap the lines into `--max-length` or `--fixed-length` (FR-LAY-05, M11.9).
    pub wrap: bool,
    /// `-r`: rotate the text block (FR-LAY-06, M11.10).
    pub rotate: bool,
    /// `--rotate-repeat`: rotate the text block and repeat it (FR-LAY-07, M11.10).
    pub rotate_repeat: bool,
    /// `--angle` of `-r` and `--rotate-repeat` (FR-LAY-06, M11.10).
    pub angle: Angle,
    /// `-F`: the text block as a flag label (FR-LAY-08, M11.11).
    pub flag: bool,
    /// `--no-fold-marks`: a flag label without fold marks (FR-LAY-08, M11.11).
    pub no_fold_marks: bool,
    /// `--cable-diameter` of a flag label (FR-LAY-08, M11.11).
    pub cable_diameter: Option<Length>,
    /// `--invert`: white on black (FR-OUT-07, M12.2).
    pub invert: bool,
    /// `--vertical`: upright letters one below the other along the tape (FR-LAY-09, M12.4).
    pub upright: bool,
    /// `--column-gap` of `--vertical`; `None` is half the font size (FR-LAY-09).
    pub column_gap: Option<Length>,
    /// `--draw-viewbox`; `None` is the bounding box of the path (FR-EXT-06, M12.6).
    pub draw_viewbox: Option<ViewBox>,
    /// `--draw-stroke`; `None` is the default of 2 px (FR-EXT-06, M12.6).
    pub draw_stroke: Option<Length>,
    /// `--draw-fill`: the area without a stroke (FR-EXT-06, M12.6).
    pub draw_fill: bool,
    /// `--image-threshold` in percent; `None` is the default (FR-EXT-11).
    pub image_threshold: Option<u8>,
    /// `--dither` (FR-EXT-11).
    pub dither: Dither,
    /// `--frame` (FR-OUT-09, M12.7).
    pub frame: Option<FrameStyle>,
    /// `--frame-stroke`; `None` is the default of 2 px (FR-OUT-09, M12.7).
    pub frame_stroke: Option<Length>,
    /// `--ligatures` (FR-TXT-06, M13.8).
    pub ligatures: Ligatures,
    /// `--direction` (FR-EXT-18).
    pub direction: Direction,
}

impl Vertical {
    /// Applies an option of the command line; it replaces the earlier value of the same option.
    pub fn apply(&mut self, setting: VerticalSetting) {
        match setting {
            VerticalSetting::VAlign(valign) => self.valign = valign,
            VerticalSetting::Distribution(distribution) => self.distribution = distribution,
            VerticalSetting::Spacing(spacing) => self.line_spacing = spacing,
            VerticalSetting::Gap(gap) => self.line_gap = gap,
            VerticalSetting::VBox(vbox) => self.vbox = vbox,
            VerticalSetting::VMargin(vmargin) => self.vmargin = vmargin,
            VerticalSetting::TightLines(tight) => self.tight_lines = tight,
            VerticalSetting::MaxLen(length) => self.max_len = length,
            VerticalSetting::MaxFontSize(size) => self.max_font_size = size,
            VerticalSetting::MinFontSize(size) => self.min_font_size = Some(size),
            VerticalSetting::FixedLen(length) => self.fixed_len = length,
            VerticalSetting::Wrap(wrap) => self.wrap = wrap,
            VerticalSetting::Rotate(rotate) => self.rotate = rotate,
            VerticalSetting::RotateRepeat(repeat) => self.rotate_repeat = repeat,
            VerticalSetting::Angle(angle) => self.angle = angle,
            VerticalSetting::Flag(flag) => self.flag = flag,
            VerticalSetting::FoldMarks(marks) => self.no_fold_marks = !marks,
            VerticalSetting::CableDiameter(diameter) => self.cable_diameter = diameter,
            VerticalSetting::Invert(invert) => self.invert = invert,
            VerticalSetting::Upright(upright) => self.upright = upright,
            VerticalSetting::ColumnGap(gap) => self.column_gap = gap,
            VerticalSetting::DrawViewBox(area) => self.draw_viewbox = area,
            VerticalSetting::DrawStroke(stroke) => self.draw_stroke = Some(stroke),
            VerticalSetting::DrawFill(fill) => self.draw_fill = fill,
            VerticalSetting::ImageThreshold(percent) => self.image_threshold = Some(percent),
            VerticalSetting::Dither(dither) => self.dither = dither,
            VerticalSetting::Frame(style) => self.frame = style,
            VerticalSetting::FrameStroke(stroke) => self.frame_stroke = Some(stroke),
            VerticalSetting::Ligatures(ligatures) => self.ligatures = ligatures,
            VerticalSetting::Direction(direction) => self.direction = direction,
        }
    }

    /// How images become black and white: `--image-threshold` or its default, `--dither`
    /// (FR-EXT-11).
    pub fn image_conversion(&self) -> Conversion {
        Conversion {
            threshold: self.image_threshold.unwrap_or(DEFAULT_IMAGE_THRESHOLD),
            dither: self.dither,
        }
    }

    /// The distribution `--valign top`/`bottom` ignores, with the `--valign` value (Q-138):
    /// `evenly` and `between`; `stack` and `around` only set how close the lines stand. Not with
    /// `--vertical`, where the two act in different directions (FR-LAY-09).
    pub fn ignored_distribution(&self) -> Option<(LineDistribution, VAlign)> {
        (!self.upright
            && self.valign.has_priority()
            && matches!(
                self.distribution,
                LineDistribution::Evenly | LineDistribution::Between
            ))
        .then_some((self.distribution, self.valign))
    }

    /// The explicit baseline distance `L = round(factor · N) + gap` in px if `--line-spacing` or
    /// `--line-gap` applies; `normal` is N, `across` the dpi across the tape.
    pub(crate) fn explicit(&self, normal: i64, across: u32) -> Option<i64> {
        if self.line_spacing.is_none() && self.line_gap.is_none() {
            return None;
        }
        let factor = i64::from(self.line_spacing.map_or(100, LineSpacing::hundredths));
        let gap = i64::from(self.line_gap.map_or(0, |gap| gap.to_px(across)));
        Some((factor * normal + 50).div_euclid(100) + gap)
    }

    /// The smallest automatic font size: `--min-font-size`, default 4 pt (Q-137).
    pub fn min_size(&self) -> FontSize {
        self.min_font_size
            .unwrap_or(FontSize::points(MIN_FONT_SIZE))
    }

    /// `--min-font-size` and `--max-font-size` if the minimum is the larger one (V31, Q-144 (3)).
    pub fn size_conflict(&self) -> Option<(FontSize, FontSize)> {
        let min = self.min_size();
        self.max_font_size
            .filter(|max| min > *max)
            .map(|max| (min, max))
    }

    /// Whether `-W` applies without `--max-length` or `--fixed-length` (V16, Q-146 (1)).
    pub fn wrap_without_length(&self) -> bool {
        self.wrap && self.max_len.is_none() && self.fixed_len.is_none()
    }

    /// Whether `-r` or `--rotate-repeat` applies (FR-LAY-06, FR-LAY-07).
    pub fn rotated(&self) -> bool {
        self.rotate || self.rotate_repeat
    }

    /// Whether `-r` meets `--rotate-repeat` (V15, Q-147 (1)).
    pub fn rotation_conflict(&self) -> bool {
        self.rotate && self.rotate_repeat
    }

    /// Whether `--rotate-repeat` applies without `--max-length` or `--fixed-length` (V16, Q-147 (4)).
    pub fn repeat_without_length(&self) -> bool {
        self.rotate_repeat && self.max_len.is_none() && self.fixed_len.is_none()
    }

    /// Whether `-F` applies without `--max-length` or `--fixed-length` (V16, Q-148 (1)).
    pub fn flag_without_length(&self) -> bool {
        self.flag && self.max_len.is_none() && self.fixed_len.is_none()
    }

    /// The first option that `--vertical` can't be combined with (V36).
    pub fn upright_conflict(&self, markdown: bool, latex: bool) -> Option<&'static str> {
        [
            (self.rotate, "rotate"),
            (self.rotate_repeat, "rotate-repeat"),
            (self.wrap, "wrap"),
            (self.flag, "flag"),
            (markdown, "markdown"),
            (latex, "latex"),
        ]
        .into_iter()
        .find_map(|(applies, option)| (self.upright && applies).then_some(option))
    }

    /// Whether `-F` meets `--rotate-repeat` (V17).
    pub fn flag_repeated(&self) -> bool {
        self.flag && self.rotate_repeat
    }

    /// Whether `-W` meets `-r` or `--rotate-repeat` (V18, Q-147 (4)).
    pub fn wrap_rotated(&self) -> bool {
        self.wrap && self.rotated()
    }

    /// Whether `--fixed-length` meets `--max-length` (V32, Q-145 (3)).
    pub fn length_conflict(&self) -> bool {
        self.fixed_len.is_some() && self.max_len.is_some()
    }

    /// Whether `--tight-lines` meets `--line-spacing` or `--line-gap` (V30, Q-143).
    pub fn tight_lines_conflict(&self) -> bool {
        self.tight_lines && (self.line_spacing.is_some() || self.line_gap.is_some())
    }

    /// The fixed baseline distance of two lines: the explicit `L` with the mean of their normal
    /// line spacings (Q-214), otherwise with `--tight-lines` `min(h, C + D)` (cap height of the
    /// lower plus descender of the upper line, Q-143); used like `L` for the size, the box
    /// distance and `stack`.
    fn distance(&self, upper: &Measures, lower: &Measures, across: u32) -> Option<i64> {
        self.explicit(i64::midpoint(upper.normal, lower.normal), across)
            .or_else(|| {
                self.tight_lines.then(|| {
                    self.touching(upper, lower)
                        .min(upper.measure_bottom - lower.cap_top)
                })
            })
    }

    /// The fixed baseline distances between `lines`, if any.
    pub(crate) fn distances(&self, lines: &[Measures], across: u32) -> Option<Vec<i64>> {
        if self.line_spacing.is_none() && self.line_gap.is_none() && !self.tight_lines {
            return None;
        }
        lines
            .windows(2)
            .map(|pair| self.distance(&pair[0], &pair[1], across))
            .collect()
    }

    /// The baseline distance at which the boxes of two lines touch: `h` for equal lines.
    fn touching(&self, upper: &Measures, lower: &Measures) -> i64 {
        self.box_height(upper) - self.rise(upper) + self.rise(lower)
    }

    /// How far the box of a line reaches above its baseline for the automatic font size. With
    /// `ink` the boxes of `around`, `evenly` and `between` end at the ink of their line.
    fn rise(&self, measures: &Measures) -> i64 {
        match self.box_edges(measures) {
            Some((top, _)) => -top,
            None if self.distribution == LineDistribution::Stack => {
                measures.measure_height - measures.measure_bottom
            }
            None => measures.measure_height,
        }
    }

    /// The line box `T..B` relative to the baseline; `None` with `ink`, whose boxes follow the
    /// ink of each line (M11.3).
    pub(crate) fn box_edges(&self, measures: &Measures) -> Option<(i64, i64)> {
        match self.vbox {
            VBox::Ink => None,
            VBox::Measure => Some((measures.measure_top, measures.measure_bottom)),
            VBox::Font => Some((-measures.ascent, measures.descent)),
            VBox::Cap => Some((measures.cap_top, measures.z_bottom)),
        }
    }

    /// The height `h` for the automatic font size: the box, with `ink` the height H of the
    /// highest measuring text.
    pub(crate) fn box_height(&self, measures: &Measures) -> i64 {
        self.box_edges(measures)
            .map_or(measures.measure_height, |(top, bottom)| bottom - top)
    }

    /// The minimum baseline distance `P` of two lines: explicit `L` or that of `--tight-lines`,
    /// otherwise their boxes touch (`h`), with `stack` `max(h, N)`.
    pub(crate) fn minimum(&self, upper: &Measures, lower: &Measures, across: u32) -> i64 {
        self.distance(upper, lower, across)
            .unwrap_or(match self.distribution {
                LineDistribution::Stack => self.stacked(upper, lower),
                _ => self.touching(upper, lower),
            })
    }

    /// The baseline distance of `stack` without a fixed one: `max(h, N)`.
    pub(crate) fn stacked(&self, upper: &Measures, lower: &Measures) -> i64 {
        self.touching(upper, lower)
            .max(i64::midpoint(upper.normal, lower.normal))
    }

    /// Height of the block of `lines` for the automatic font size, from the highest to the lowest
    /// edge of its boxes: `(lines − 1) · P + h` for equal lines.
    pub(crate) fn block_height(&self, lines: &[Measures], across: u32) -> i64 {
        let mut baseline = 0;
        let mut edges: Option<(i64, i64)> = None;
        for (index, line) in lines.iter().enumerate() {
            if let Some(upper) = index.checked_sub(1).and_then(|index| lines.get(index)) {
                baseline += self.minimum(upper, line, across);
            }
            let top = baseline - self.rise(line);
            let bottom = top + self.box_height(line);
            edges = Some(edges.map_or((top, bottom), |(highest, lowest)| {
                (highest.min(top), lowest.max(bottom))
            }));
        }
        edges.map_or(0, |(top, bottom)| bottom - top)
    }

    /// Whether lines may overlap: an explicit distance below `h`, `cap`, whose descenders reach
    /// out of the box (Q-139 (2)), or `--tight-lines` (Q-143).
    pub(crate) fn may_overlap(&self, lines: &[Measures], across: u32) -> bool {
        lines.windows(2).any(|pair| {
            self.vbox == VBox::Cap
                || self.tight_lines
                || self
                    .explicit(i64::midpoint(pair[0].normal, pair[1].normal), across)
                    .is_some_and(|distance| distance < self.touching(&pair[0], &pair[1]))
        })
    }

    /// Whether the automatic font size is reduced while the ink does not fit (Q-128, Q-139), or
    /// with `--tight-lines` while lines overlap (Q-143).
    pub(crate) fn shrinks(&self) -> bool {
        matches!(self.vbox, VBox::Font | VBox::Cap) || self.tight_lines
    }

    /// Whether a smaller automatic size may cure `error`: ink beyond the tape, and with `cap`
    /// overlapping lines (Q-139), as with `--tight-lines` (Q-143).
    pub(crate) fn shrinkable(&self, error: &TextError) -> bool {
        match error {
            TextError::TooLarge { .. } => true,
            TextError::LinesOverlap { .. }
            | TextError::LettersOverlap { .. }
            | TextError::RuleOverlaps { .. } => self.vbox == VBox::Cap || self.tight_lines,
            _ => false,
        }
    }

    /// Characters added to the measuring text after the ASCII suffix: `--measure-extra` with
    /// `--vbox measure` (Q-141); none otherwise (C-compatible).
    pub(crate) fn measuring_extra<'a>(&self, extra: &'a str) -> &'a str {
        if self.vbox == VBox::Measure {
            extra
        } else {
            ""
        }
    }
}

/// The measures of a block at one font size, in px relative to the baseline (y down).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Measures {
    /// Highest top of the measuring texts.
    pub measure_top: i64,
    /// Lowest bottom of the measuring texts.
    pub measure_bottom: i64,
    /// Height H of the highest measuring text.
    pub measure_height: i64,
    /// Normal line spacing N.
    pub normal: i64,
    /// Ascender of the font (positive).
    pub ascent: i64,
    /// Descender of the font (positive below the baseline).
    pub descent: i64,
    /// Top of `H` (negative).
    pub cap_top: i64,
    /// Bottom of `z`.
    pub z_bottom: i64,
}

impl Measures {
    /// The measures of a row of letters with these and the `other` measures side by side
    /// (`--vertical` with columns in different fonts or sizes, Q-214).
    pub(crate) fn beside(self, other: Self) -> Self {
        Self {
            measure_top: self.measure_top.min(other.measure_top),
            measure_bottom: self.measure_bottom.max(other.measure_bottom),
            measure_height: self.measure_height.max(other.measure_height),
            normal: self.normal.max(other.normal),
            ascent: self.ascent.max(other.ascent),
            descent: self.descent.max(other.descent),
            cap_top: self.cap_top.min(other.cap_top),
            z_bottom: self.z_bottom.max(other.z_bottom),
        }
    }

    /// The measures with the ink boxes `top..bottom` of the measuring texts of the lines.
    pub(crate) fn with_measuring_texts(self, boxes: impl IntoIterator<Item = (i64, i64)>) -> Self {
        let boxes: Vec<(i64, i64)> = boxes.into_iter().collect();
        Self {
            measure_top: boxes.iter().map(|b| b.0).min().unwrap_or(0),
            measure_bottom: boxes.iter().map(|b| b.1).max().unwrap_or(0),
            measure_height: boxes.iter().map(|b| b.1 - b.0).max().unwrap_or(0),
            ..self
        }
    }
}

/// One line for [`place`]: its ink relative to its baseline (`top` negative above it, `bottom`
/// one past the lowest row) and the top of its box (with `ink` `ofs − max_height`, FR-TXT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineInk {
    pub top: i64,
    pub bottom: i64,
    pub box_top: i64,
}

impl LineInk {
    /// A line of `--vbox ink` with the ink `top..bottom` and the descender correction `ofs`.
    pub(crate) fn ink(top: i64, bottom: i64, ofs: i64, max_height: i64) -> Self {
        Self {
            top,
            bottom,
            box_top: ofs - max_height,
        }
    }
}

/// What [`place`] needs besides the lines.
pub(crate) struct Frame {
    /// Tape width in px.
    pub print_width: i64,
    /// The boxes of the lines.
    pub boxes: Vec<LineBox>,
    /// The explicit distances `L` between the lines, if any.
    pub explicit: Option<Vec<i64>>,
    /// The baseline distances of `stack` without explicit ones: `max(h, N)`.
    pub stack: Vec<i64>,
}

impl Frame {
    /// The frame of lines with the measures `lines`; `heights` are the `max_height` of FR-TXT-05,
    /// the heights of the boxes with `ink`.
    pub(crate) fn new(
        vertical: &Vertical,
        print_width: i64,
        lines: &[Measures],
        heights: &[i64],
        across: u32,
    ) -> Self {
        let line_box = |(measures, height): (&Measures, &i64)| {
            let edges = vertical.box_edges(measures);
            LineBox {
                height: edges.map_or(*height, |(top, bottom)| bottom - top),
                edges,
            }
        };
        Self {
            print_width,
            boxes: lines.iter().zip(heights).map(line_box).collect(),
            explicit: vertical.distances(lines, across),
            stack: lines
                .windows(2)
                .map(|pair| vertical.stacked(&pair[0], &pair[1]))
                .collect(),
        }
    }
}

/// The box of a line for its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineBox {
    /// `max_height` of FR-TXT-05 with `ink`, else the height of the box.
    pub height: i64,
    /// The box `T..B` of `measure`, `font` and `cap`; `None` with `ink`.
    pub edges: Option<(i64, i64)>,
}

impl LineBox {
    /// How far the box reaches above the baseline, with `ink` without the descender correction.
    fn rise(&self) -> i64 {
        self.edges.map_or(self.height, |(top, _)| -top)
    }
}

/// Where the lines go: their baselines, and the rows they occupy (`start..end`) for the
/// horizontal rules of Markdown (FR-MD-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placement {
    pub baselines: Vec<i64>,
    pub spans: Vec<(i64, i64)>,
}

/// Errors that `-f` turns into warnings (FR-CLI-14, Q-131): returned at once without `-f`,
/// collected with it.
#[derive(Debug, Default)]
pub(crate) struct Problems {
    force: bool,
    found: Vec<TextError>,
}

impl Problems {
    /// Every problem is an error.
    pub(crate) fn strict() -> Self {
        Self::default()
    }

    /// With `force` the problems are collected instead (`-f`).
    pub(crate) fn new(force: bool) -> Self {
        Self {
            force,
            found: Vec::new(),
        }
    }

    /// Whether problems are collected (`-f`).
    pub(crate) fn force(&self) -> bool {
        self.force
    }

    /// Reports `error`: `Err` without `-f`, otherwise collected.
    ///
    /// # Errors
    /// `error` without `-f`.
    pub(crate) fn report(&mut self, error: TextError) -> Result<(), TextError> {
        if self.force {
            self.found.push(error);
            Ok(())
        } else {
            Err(error)
        }
    }

    /// The collected problems.
    pub(crate) fn into_found(self) -> Vec<TextError> {
        self.found
    }
}

/// Whether `-f` can turn `error` into a warning (FR-CLI-14).
pub(crate) fn forceable(error: &TextError) -> bool {
    matches!(
        error,
        TextError::TooLarge { .. }
            | TextError::LinesOverlap { .. }
            | TextError::LettersOverlap { .. }
            | TextError::RuleOverlaps { .. }
    )
}

/// Places the lines across the tape (FR-TXT-07).
///
/// # Errors
/// [`TextError::TooLarge`] if the block is higher than the tape.
#[cfg(test)]
pub(crate) fn place(
    vertical: &Vertical,
    lines: &[LineInk],
    frame: &Frame,
    too_large: TextError,
) -> Result<Placement, TextError> {
    place_with(vertical, lines, frame, too_large, &mut Problems::strict())
}

/// Places the lines across the tape (FR-TXT-07); a block higher than the tape is reported to
/// `problems` and, with `-f`, placed by `--valign` without extra space (FR-CLI-14).
///
/// # Errors
/// [`TextError::TooLarge`] if the block is higher than the tape, without `-f`.
pub(crate) fn place_with(
    vertical: &Vertical,
    lines: &[LineInk],
    frame: &Frame,
    too_large: TextError,
    problems: &mut Problems,
) -> Result<Placement, TextError> {
    if vertical.distribution == LineDistribution::Stack {
        return stack(vertical, lines, frame, too_large, problems);
    }
    let count = i64::try_from(lines.len().max(1)).unwrap_or(i64::MAX);
    // the tops of the boxes without extra space: touching, or their baselines `L` apart
    let mut tops = Vec::with_capacity(lines.len());
    let mut next = 0;
    for (index, line_box) in frame.boxes.iter().take(lines.len()).enumerate() {
        tops.push(next);
        next += match (&frame.explicit, frame.boxes.get(index + 1)) {
            (Some(distances), Some(lower)) => {
                distances.get(index).copied().unwrap_or(0) + line_box.rise() - lower.rise()
            }
            _ => line_box.height,
        };
    }
    let boxes = || tops.iter().zip(&frame.boxes);
    let highest = tops.iter().copied().min().unwrap_or(0);
    let lowest = boxes().map(|(top, line_box)| top + line_box.height).max();
    let content = lowest.unwrap_or(0) - highest;
    let free = frame.print_width - content;
    if free < 0 {
        problems.report(too_large)?;
    }
    // `--valign top`/`bottom`: a compact block at the edge (Q-138); `-f`: the same when the
    // block is too high (FR-CLI-14)
    let (extra, start) = match vertical.distribution {
        _ if vertical.valign.has_priority() || free < 0 => (0, vertical.valign.above(free)),
        LineDistribution::Evenly => {
            let extra = free / (count + 1);
            (extra, extra)
        }
        LineDistribution::Between if count > 1 => (free / (count - 1), 0),
        LineDistribution::Between => (0, vertical.valign.above(free)),
        LineDistribution::Around | LineDistribution::Stack => {
            let extra = free / count;
            (extra, extra / 2)
        }
    };
    let mut placement = Placement {
        baselines: Vec::with_capacity(lines.len()),
        spans: Vec::with_capacity(lines.len()),
    };
    for ((index, line), (top, line_box)) in (0i64..).zip(lines).zip(boxes()) {
        let top = start + top - highest + index * extra;
        placement.baselines.push(top - line.box_top);
        placement.spans.push((top, top + line_box.height));
    }
    Ok(placement)
}

/// `stack`: baselines exactly `L` or `max(h, N)` apart, the block from its highest to its lowest
/// ink (with `ink`) or from the first to the last box placed by `--valign`.
fn stack(
    vertical: &Vertical,
    lines: &[LineInk],
    frame: &Frame,
    too_large: TextError,
    problems: &mut Problems,
) -> Result<Placement, TextError> {
    let distances = frame.explicit.as_ref().unwrap_or(&frame.stack);
    let edges: Vec<(i64, i64)> = lines
        .iter()
        .zip(&frame.boxes)
        .map(|(line, line_box)| line_box.edges.unwrap_or((line.top, line.bottom)))
        .collect();
    let mut baselines = vec![0; lines.len()];
    for index in 1..lines.len() {
        baselines[index] = baselines[index - 1] + distances.get(index - 1).copied().unwrap_or(0);
    }
    let ends = || baselines.iter().zip(&edges);
    let top = ends().map(|(baseline, edges)| baseline + edges.0).min();
    let bottom = ends().map(|(baseline, edges)| baseline + edges.1).max();
    let (top, bottom) = (top.unwrap_or(0), bottom.unwrap_or(0));
    let height = bottom - top;
    if height > frame.print_width {
        problems.report(too_large)?;
    }
    let shift = vertical.valign.above(frame.print_width - height) - top;
    let baselines: Vec<i64> = baselines.iter().map(|baseline| baseline + shift).collect();
    let spans = baselines
        .iter()
        .zip(&edges)
        .map(|(baseline, (top, bottom))| (baseline + top, baseline + bottom))
        .collect();
    Ok(Placement { baselines, spans })
}

/// Whether the ink of every line lies on the tape (FR-TXT-07, Q-128, Q-139).
pub(crate) fn ink_fits(placement: &Placement, lines: &[LineInk], print_width: i64) -> bool {
    placement
        .baselines
        .iter()
        .zip(lines)
        .filter(|(_, line)| line.bottom > line.top)
        .all(|(baseline, line)| baseline + line.top >= 0 && baseline + line.bottom <= print_width)
}

/// Checks that no pixel is inked by two lines (FR-TXT-07; dots side by side are allowed, Q-139)
/// and joins the lines into `target`.
///
/// # Errors
/// [`TextError::LinesOverlap`] with the 1-based numbers of the first two such lines.
pub(crate) fn join_lines(target: &mut Bitmap, lines: &[Bitmap]) -> Result<(), TextError> {
    join_lines_with(target, lines, &mut Problems::strict())
}

/// [`join_lines`], with every overlapping pair reported to `problems` (`-f`: drawn over each
/// other, FR-CLI-14).
///
/// # Errors
/// [`TextError::LinesOverlap`] without `-f`.
pub(crate) fn join_lines_with(
    target: &mut Bitmap,
    lines: &[Bitmap],
    problems: &mut Problems,
) -> Result<(), TextError> {
    for (second, later) in lines.iter().enumerate().skip(1) {
        for (first, earlier) in lines.iter().enumerate().take(second) {
            if overlap(earlier, later) {
                problems.report(TextError::LinesOverlap {
                    first: first + 1,
                    second: second + 1,
                })?;
            }
        }
    }
    for line in lines {
        for y in 0..line.height().min(target.height()) {
            for x in 0..line.width().min(target.width()) {
                if line.get(x, y) {
                    target.set(x, y, true);
                }
            }
        }
    }
    Ok(())
}

/// Whether a pixel is black in both `a` and `b`.
pub(crate) fn overlap(a: &Bitmap, b: &Bitmap) -> bool {
    let (width, height) = (a.width().min(b.width()), a.height().min(b.height()));
    (0..height).any(|y| (0..width).any(|x| a.get(x, y) && b.get(x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_size::FontSize;

    fn too_large() -> TextError {
        TextError::TooLarge {
            size: FontSize::points(10),
            lines: 2,
        }
    }

    fn ink(top: i64, bottom: i64, ofs: i64) -> LineInk {
        LineInk::ink(top, bottom, ofs, 20)
    }

    fn frame(explicit: Option<i64>) -> Frame {
        Frame {
            print_width: 76,
            boxes: vec![
                LineBox {
                    height: 20,
                    edges: None,
                };
                3
            ],
            explicit: explicit.map(|distance| vec![distance; 2]),
            stack: vec![24; 2],
        }
    }

    /// Measures with the measuring-text height `height` and the line spacing `normal`.
    fn measures(height: i64, normal: i64) -> Measures {
        Measures {
            measure_top: -height,
            measure_bottom: 0,
            measure_height: height,
            normal,
            ..Measures::default()
        }
    }

    /// The minimum distance of two equal lines.
    fn minimum(vertical: &Vertical, measures: &Measures) -> i64 {
        vertical.minimum(measures, measures, 180)
    }

    #[test]
    fn q_214_lines_of_different_heights() {
        // a title of 40 rows above a line of 10: boxes of their own height
        let heights = [40, 10];
        let lines = [
            LineInk::ink(-38, 0, 0, heights[0]),
            LineInk::ink(-8, 2, 2, heights[1]),
        ];
        let measured = [measures(40, 48), measures(10, 12)];
        let placed = |vertical: &Vertical| {
            let frame = Frame::new(vertical, 76, &measured, &heights, 180);
            place(vertical, &lines, &frame, too_large()).unwrap()
        };
        let around = Vertical::default();
        assert_eq!(around.block_height(&measured, 180), 50);
        // free 26, 13 per line
        assert_eq!(placed(&around).spans, vec![(6, 46), (59, 69)]);
        assert_eq!(placed(&around).baselines, vec![46, 67]);
        let top = vertical(LineDistribution::Around, VAlign::Top);
        assert_eq!(placed(&top).spans, vec![(0, 40), (40, 50)]);
        // an explicit distance is the one of the baselines: the mean of N, (48 + 12) / 2, and 5
        let gap = Vertical {
            line_gap: Some(Length::Px(5)),
            ..top
        };
        assert_eq!(gap.distances(&measured, 180), Some(vec![35]));
        assert_eq!(placed(&gap).spans, vec![(0, 40), (65, 75)]);
        assert_eq!(gap.block_height(&measured, 180), 75);
        // `stack`: the boxes touch if the mean of N is smaller
        let stack = vertical(LineDistribution::Stack, VAlign::Top);
        assert_eq!(placed(&stack).baselines, vec![38, 68]);
    }

    #[test]
    fn fr_txt_07_vbox_boxes() {
        // M11.3: T..B relative to the baseline
        let m = Measures {
            measure_top: -30,
            measure_bottom: 8,
            measure_height: 36,
            normal: 40,
            ascent: 32,
            descent: 9,
            cap_top: -24,
            z_bottom: 1,
        };
        let with = |vbox| Vertical {
            vbox,
            ..Vertical::default()
        };
        assert_eq!(with(VBox::Ink).box_edges(&m), None);
        assert_eq!(with(VBox::Ink).box_height(&m), 36);
        assert_eq!(with(VBox::Measure).box_edges(&m), Some((-30, 8)));
        assert_eq!(with(VBox::Font).box_edges(&m), Some((-32, 9)));
        assert_eq!(with(VBox::Cap).box_edges(&m), Some((-24, 1)));
        assert_eq!(with(VBox::Cap).block_height(&[m; 3], 180), 3 * 25);
        assert!(with(VBox::Cap).shrinks() && with(VBox::Font).shrinks());
        assert!(!with(VBox::Ink).shrinks() && !with(VBox::Measure).shrinks());
        let overlap = TextError::LinesOverlap {
            first: 1,
            second: 2,
        };
        assert!(with(VBox::Cap).shrinkable(&overlap));
        assert!(!with(VBox::Font).shrinkable(&overlap));
        assert!(with(VBox::Font).shrinkable(&too_large()));
        assert_eq!(VBox::parse("cap"), Some(VBox::Cap));
        assert_eq!(VBox::parse("measure"), Some(VBox::Measure));
        assert_eq!(VBox::parse("Ink"), None);
    }

    #[test]
    fn fr_txt_07_vbox_placement() {
        // the same box for every line: the baselines are box top − T
        let lines = [
            LineInk {
                top: -20,
                bottom: 0,
                box_top: -24,
            },
            LineInk {
                top: -10,
                bottom: 6,
                box_top: -24,
            },
        ];
        let boxes = Frame {
            boxes: vec![
                LineBox {
                    height: 25,
                    edges: Some((-24, 1)),
                };
                2
            ],
            ..frame(None)
        };
        let evenly = place(
            &vertical(LineDistribution::Evenly, VAlign::Center),
            &lines,
            &boxes,
            too_large(),
        )
        .unwrap();
        // free 26, three gaps of 8
        assert_eq!(evenly.spans, vec![(8, 33), (41, 66)]);
        assert_eq!(evenly.baselines, vec![32, 65]);
        assert!(ink_fits(&evenly, &lines, 76));
        assert!(!ink_fits(&evenly, &lines, 70));
        // stack: from the first box to the last, not the ink
        let stack = place(
            &vertical(LineDistribution::Stack, VAlign::Top),
            &lines,
            &Frame {
                stack: vec![30],
                ..boxes
            },
            too_large(),
        )
        .unwrap();
        assert_eq!(stack.baselines, vec![24, 54]);
        assert_eq!(stack.spans, vec![(0, 25), (30, 55)]);
    }

    fn vertical(distribution: LineDistribution, valign: VAlign) -> Vertical {
        Vertical {
            valign,
            distribution,
            ..Vertical::default()
        }
    }

    #[test]
    fn fr_txt_07_parse() {
        assert_eq!(VAlign::parse("top"), Some(VAlign::Top));
        assert_eq!(VAlign::parse("bottom"), Some(VAlign::Bottom));
        assert_eq!(VAlign::parse("center"), Some(VAlign::Center));
        assert_eq!(VAlign::parse("c"), None);
        for (text, value) in [
            ("around", LineDistribution::Around),
            ("evenly", LineDistribution::Evenly),
            ("between", LineDistribution::Between),
            ("stack", LineDistribution::Stack),
        ] {
            assert_eq!(LineDistribution::parse(text), Some(value));
        }
        assert_eq!(LineDistribution::parse("Stack"), None);
        assert_eq!(LineSpacing::parse("0.5"), Some(LineSpacing::MIN));
        assert_eq!(LineSpacing::parse("5"), Some(LineSpacing::MAX));
        assert_eq!(
            LineSpacing::parse("1,2").map(|s| s.to_string()),
            Some("1.2".into())
        );
        for text in ["0.49", "5.01", "0", "-1", "1x", "1.234", ""] {
            assert_eq!(LineSpacing::parse(text), None, "{text}");
        }
        assert_eq!(LineSpacing::from_number(1.5), LineSpacing::parse("1.5"));
        assert_eq!(LineSpacing::from_number(0.4), None);
        assert!(line_gap_in_range(Length::mm(20)));
        assert!(line_gap_in_range(Length::Px(0)));
        assert!(line_gap_in_range(Length::Px(300)));
        assert!(!line_gap_in_range(Length::CentiMm(2001)));
        assert!(!line_gap_in_range(Length::Px(301)));
    }

    #[test]
    fn fr_txt_07_explicit_distance() {
        let mut v = Vertical::default();
        assert_eq!(v.explicit(30, 180), None);
        assert_eq!(minimum(&v, &measures(25, 30)), 25);
        v.apply(VerticalSetting::Distribution(LineDistribution::Stack));
        assert_eq!(minimum(&v, &measures(25, 30)), 30);
        assert_eq!(minimum(&v, &measures(35, 30)), 35);
        v.apply(VerticalSetting::Spacing(Some(LineSpacing(150))));
        assert_eq!(v.explicit(30, 180), Some(45));
        v.apply(VerticalSetting::Gap(Some(Length::mm(1))));
        // 1 mm at 180 dpi = 7 px
        assert_eq!(v.explicit(30, 180), Some(52));
        assert_eq!(v.block_height(&[measures(25, 30); 3], 180), 2 * 52 + 25);
        let gap_only = Vertical {
            line_gap: Some(Length::Px(4)),
            ..Vertical::default()
        };
        assert_eq!(gap_only.explicit(30, 180), Some(34));
    }

    #[test]
    fn fr_lay_03_limits() {
        let mut v = Vertical::default();
        assert_eq!(v.min_size(), FontSize::points(4));
        assert_eq!(v.size_conflict(), None);
        v.apply(VerticalSetting::MaxFontSize(Some(FontSize::points(3))));
        // V31 also with the default minimum
        assert_eq!(
            v.size_conflict(),
            Some((FontSize::points(4), FontSize::points(3)))
        );
        v.apply(VerticalSetting::MinFontSize(FontSize::points(3)));
        assert_eq!(v.size_conflict(), None);
        v.apply(VerticalSetting::MaxFontSize(None));
        assert_eq!(v.max_font_size, None);
        assert_eq!(VerticalSetting::MaxLen(None).option(), "max-length");
        assert_eq!(VerticalSetting::FixedLen(None).option(), "fixed-length");
        assert_eq!(VerticalSetting::Wrap(false).option(), "no-wrap");
        // V16
        v.apply(VerticalSetting::Wrap(true));
        assert!(v.wrap_without_length());
        v.apply(VerticalSetting::MaxLen(Some(Length::mm(30))));
        assert!(!v.wrap_without_length());
        v.apply(VerticalSetting::MaxLen(None));
        // V32
        v.apply(VerticalSetting::FixedLen(Some(Length::mm(20))));
        assert!(!v.length_conflict());
        v.apply(VerticalSetting::MaxLen(Some(Length::mm(30))));
        assert!(v.length_conflict());
        v.apply(VerticalSetting::FixedLen(None));
        assert!(!v.length_conflict());
        assert_eq!(
            VerticalSetting::MinFontSize(FontSize::points(3)).option(),
            "min-font-size"
        );
    }

    #[test]
    fn fr_txt_07_tight_lines() {
        // Q-143: P = min(h, C + D), used like an explicit L; never apart, no effect with `cap`
        let m = Measures {
            measure_top: -20,
            measure_bottom: 5,
            measure_height: 25,
            normal: 29,
            ascent: 23,
            descent: 6,
            cap_top: -17,
            z_bottom: 0,
        };
        let mut v = Vertical::default();
        assert_eq!(v.distance(&m, &m, 180), None);
        assert!(!v.may_overlap(&[m; 2], 180) && !v.shrinks());
        v.apply(VerticalSetting::TightLines(true));
        assert_eq!(v.distance(&m, &m, 180), Some(22));
        assert_eq!(v.block_height(&[m; 3], 180), 2 * 22 + 25);
        assert!(v.may_overlap(&[m; 2], 180) && !v.may_overlap(&[m], 180) && v.shrinks());
        assert!(v.shrinkable(&TextError::LinesOverlap {
            first: 1,
            second: 2
        }));
        v.apply(VerticalSetting::Distribution(LineDistribution::Stack));
        assert_eq!(minimum(&v, &m), 22);
        v.apply(VerticalSetting::VBox(VBox::Cap));
        assert_eq!(v.distance(&m, &m, 180), Some(v.box_height(&m)));
        v.apply(VerticalSetting::VBox(VBox::Font));
        assert_eq!(v.distance(&m, &m, 180), Some(22));
        assert!(!v.tight_lines_conflict());
        v.apply(VerticalSetting::Gap(Some(Length::Px(4))));
        // V30; in the renderer the explicit L wins
        assert!(v.tight_lines_conflict());
        assert_eq!(v.distance(&m, &m, 180), Some(33));
        v.apply(VerticalSetting::Gap(None));
        v.apply(VerticalSetting::TightLines(false));
        assert_eq!(v.distance(&m, &m, 180), None);
        assert_eq!(VerticalSetting::TightLines(true).option(), "tight-lines");
        assert_eq!(
            VerticalSetting::TightLines(false).option(),
            "no-tight-lines"
        );
    }

    #[test]
    fn fr_txt_07_around_is_fr_txt_05() {
        // the C formula: i · (pw / n) + max_height − ofs + (unused / n) / 2
        let ofs = [0, 5, 0];
        let lines = [
            ink(-15, 0, ofs[0]),
            ink(-15, 5, ofs[1]),
            ink(-10, 0, ofs[2]),
        ];
        let placement = place(&Vertical::default(), &lines, &frame(None), too_large()).unwrap();
        let unused = 76 - 3 * 20;
        let expected: Vec<i64> = (0i64..)
            .zip(ofs)
            .map(|(i, ofs)| i * (76 / 3) + 20 - ofs + (unused / 3) / 2)
            .collect();
        assert_eq!(placement.baselines, expected);
    }

    #[test]
    fn fr_txt_07_evenly_and_between() {
        let lines = [ink(-15, 0, 0), ink(-15, 0, 0)];
        let evenly = place(
            &vertical(LineDistribution::Evenly, VAlign::Center),
            &lines,
            &frame(None),
            too_large(),
        )
        .unwrap();
        // free 36, three gaps of 12
        assert_eq!(evenly.spans, vec![(12, 32), (44, 64)]);
        let between = place(
            &vertical(LineDistribution::Between, VAlign::Center),
            &lines,
            &frame(None),
            too_large(),
        )
        .unwrap();
        assert_eq!(between.spans, vec![(0, 20), (56, 76)]);
        // Q-138 (2): a single line with `between` follows `--valign`
        for (valign, start) in [(VAlign::Top, 0), (VAlign::Center, 28), (VAlign::Bottom, 56)] {
            let single = place(
                &vertical(LineDistribution::Between, valign),
                &lines[..1],
                &frame(None),
                too_large(),
            )
            .unwrap();
            assert_eq!(single.spans, vec![(start, start + 20)], "{valign:?}");
        }
    }

    #[test]
    fn q_138_valign_top_and_bottom_take_priority() {
        let lines = [ink(-15, 0, 0), ink(-15, 0, 0)];
        for distribution in [
            LineDistribution::Around,
            LineDistribution::Evenly,
            LineDistribution::Between,
        ] {
            // a compact block of the boxes: 36 rows free
            for (valign, start) in [(VAlign::Top, 0), (VAlign::Bottom, 36)] {
                let placement = place(
                    &vertical(distribution, valign),
                    &lines,
                    &frame(None),
                    too_large(),
                )
                .unwrap();
                assert_eq!(
                    placement.spans,
                    vec![(start, start + 20), (start + 20, start + 40)],
                    "{distribution:?} {valign:?}"
                );
            }
        }
        // around with an explicit distance: the boxes L apart
        let placement = place(
            &vertical(LineDistribution::Around, VAlign::Bottom),
            &lines,
            &frame(Some(30)),
            too_large(),
        )
        .unwrap();
        assert_eq!(placement.spans, vec![(26, 46), (56, 76)]);
        // only evenly and between are reported as ignored
        let ignored = |distribution, valign| vertical(distribution, valign).ignored_distribution();
        assert_eq!(
            ignored(LineDistribution::Evenly, VAlign::Top),
            Some((LineDistribution::Evenly, VAlign::Top))
        );
        assert_eq!(
            ignored(LineDistribution::Between, VAlign::Bottom),
            Some((LineDistribution::Between, VAlign::Bottom))
        );
        assert_eq!(ignored(LineDistribution::Around, VAlign::Top), None);
        assert_eq!(ignored(LineDistribution::Stack, VAlign::Top), None);
        assert_eq!(ignored(LineDistribution::Evenly, VAlign::Center), None);
    }

    #[test]
    fn q_138_normal_resets() {
        let mut v = Vertical::default();
        v.apply(VerticalSetting::Spacing(LineSpacing::parse("2")));
        v.apply(VerticalSetting::Gap(Some(Length::Px(3))));
        assert_eq!(v.explicit(30, 180), Some(63));
        v.apply(VerticalSetting::Spacing(None));
        assert_eq!(v.explicit(30, 180), Some(33));
        v.apply(VerticalSetting::Gap(None));
        assert_eq!(v.explicit(30, 180), None);
    }

    #[test]
    fn fr_txt_07_explicit_box_distance() {
        let lines = [ink(-15, 0, 0), ink(-15, 0, 0)];
        let around = place(&Vertical::default(), &lines, &frame(Some(30)), too_large()).unwrap();
        // content 50, free 26: box distance 30 + 13, first box at 6
        assert_eq!(around.spans, vec![(6, 26), (49, 69)]);
        assert_eq!(
            place(&Vertical::default(), &lines, &frame(Some(57)), too_large()),
            Err(too_large())
        );
    }

    #[test]
    fn fr_txt_07_stack_and_valign() {
        let lines = [ink(-15, 0, 0), ink(-15, 5, 5)];
        for (valign, top) in [(VAlign::Top, 0), (VAlign::Center, 16), (VAlign::Bottom, 32)] {
            let placement = place(
                &vertical(LineDistribution::Stack, valign),
                &lines,
                &frame(None),
                too_large(),
            )
            .unwrap();
            // block from −15 to 24 + 5: 44 rows, 32 free
            assert_eq!(placement.baselines, vec![top + 15, top + 39], "{valign:?}");
            assert_eq!(placement.spans[0].0, top);
            assert_eq!(placement.spans[1].1, top + 44);
        }
        let mut tall = vertical(LineDistribution::Stack, VAlign::Center);
        tall.line_gap = Some(Length::Px(50));
        assert_eq!(
            place(&tall, &lines, &frame(Some(70)), too_large()),
            Err(too_large())
        );
    }

    #[test]
    fn fr_txt_07_overlap() {
        let gap = |px| Vertical {
            line_gap: Some(Length::Px(px)),
            ..Vertical::default()
        };
        // N = 30, h = H = 30
        assert!(!Vertical::default().may_overlap(&[measures(30, 30); 2], 180));
        assert!(!gap(0).may_overlap(&[measures(30, 30); 2], 180));
        assert!(gap(0).may_overlap(&[measures(31, 30); 2], 180));
        assert!(!gap(0).may_overlap(&[measures(31, 30)], 180));
        let cap = Vertical {
            vbox: VBox::Cap,
            ..Vertical::default()
        };
        assert!(cap.may_overlap(&[measures(30, 30); 2], 180));
        let mut a = Bitmap::new(10, 10);
        let mut b = Bitmap::new(10, 10);
        a.set(3, 3, true);
        b.set(5, 5, true);
        let mut target = Bitmap::new(10, 10);
        assert_eq!(join_lines(&mut target, &[a.clone(), b.clone()]), Ok(()));
        assert!(target.get(3, 3) && target.get(5, 5));
        // Q-139: touching dots, also diagonally, are allowed
        b.set(4, 4, true);
        b.set(3, 4, true);
        assert_eq!(
            join_lines(&mut Bitmap::new(10, 10), &[a.clone(), b.clone()]),
            Ok(())
        );
        b.set(3, 3, true);
        assert_eq!(
            join_lines(&mut Bitmap::new(10, 10), &[a, Bitmap::new(10, 10), b]),
            Err(TextError::LinesOverlap {
                first: 1,
                second: 3
            })
        );
    }
}
