// SPDX-License-Identifier: GPL-3.0-only
//! The settings that apply to the following print commands (FR-CLI-03): one option with its value
//! ([`Setting`]) and all of them in effect for a print command ([`JobSettings`]).

use crate::bidi::Direction;
use crate::drawing::ViewBox;
use crate::font::AUTO_FONT;
use crate::font_size::FontSize;
use crate::frame::FrameStyle;
use crate::image::{Conversion, DEFAULT_IMAGE_THRESHOLD, Dither};
use crate::length::{Ends, Length};
use crate::symbol_fonts::SymbolFonts;
use crate::text::{Align, Ligatures, MIN_FONT_SIZE};
use crate::vertical::{Angle, LineDistribution, LineSpacing, VAlign, VBox};

/// One of the order-dependent options of the font (FR-CLI-03, Q-212).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontSetting {
    /// `--font` (FR-TXT-03).
    Font(String),
    /// `--code-font` (FR-MD-07).
    CodeFont(String),
    /// `--symbol-fonts` (FR-TXT-03, Q-218).
    SymbolFonts(SymbolFonts),
    /// `--font-size` (FR-TXT-04).
    Size(FontSize),
}

/// The font of a line (FR-TXT-03, Q-214).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontSettings {
    /// `--font`.
    pub font: String,
    /// `--code-font`.
    pub code_font: String,
    /// `--symbol-fonts`.
    pub symbol_fonts: SymbolFonts,
    /// `--font-size`; [`FontSize::AUTOMATIC`]: the common size of all such lines.
    pub size: FontSize,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            font: AUTO_FONT.to_owned(),
            code_font: AUTO_FONT.to_owned(),
            symbol_fonts: SymbolFonts::default(),
            size: FontSize::AUTOMATIC,
        }
    }
}

impl FontSettings {
    /// Applies an option; it replaces the earlier value of the same option (Q-212).
    pub(crate) fn apply(&mut self, setting: FontSetting) {
        match setting {
            FontSetting::Font(font) => self.font = font,
            FontSetting::CodeFont(font) => self.code_font = font,
            FontSetting::SymbolFonts(fonts) => self.symbol_fonts = fonts,
            FontSetting::Size(size) => self.size = size,
        }
    }

    /// The size of the line if the automatic size of the block is `automatic`.
    pub(crate) fn size_at(&self, automatic: FontSize) -> FontSize {
        if self.size.is_automatic() {
            automatic
        } else {
            self.size
        }
    }
}

/// One of the order-dependent options with its value (FR-CLI-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setting {
    /// `--font`, `--code-font`, `--symbol-fonts` or `--font-size` (Q-212).
    Font(FontSetting),
    /// `-a` (FR-TXT-05, Q-91).
    Align(Align),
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

/// The order-dependent settings in effect for a print command (FR-CLI-03).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct JobSettings {
    /// `--font`, `--code-font`, `--symbol-fonts` and `--font-size`.
    pub fonts: FontSettings,
    /// `-a`; `None` if not given: by the direction of the text (FR-EXT-18).
    pub align: Option<Align>,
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
    /// `--fold-marks` of a flag label (FR-LAY-08, M11.11).
    pub fold_marks: bool,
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

impl Default for JobSettings {
    fn default() -> Self {
        Self {
            fonts: FontSettings::default(),
            align: None,
            valign: VAlign::default(),
            distribution: LineDistribution::default(),
            line_spacing: None,
            line_gap: None,
            vbox: VBox::default(),
            vmargin: Ends::default(),
            tight_lines: false,
            max_len: None,
            max_font_size: None,
            min_font_size: None,
            fixed_len: None,
            wrap: false,
            rotate: false,
            rotate_repeat: false,
            angle: Angle::default(),
            flag: false,
            fold_marks: true,
            cable_diameter: None,
            invert: false,
            upright: false,
            column_gap: None,
            draw_viewbox: None,
            draw_stroke: None,
            draw_fill: false,
            image_threshold: None,
            dither: Dither::default(),
            frame: None,
            frame_stroke: None,
            ligatures: Ligatures::default(),
            direction: Direction::default(),
        }
    }
}

impl JobSettings {
    /// Applies an option of the command line; it replaces the earlier value of the same option.
    pub fn apply(&mut self, setting: Setting) {
        match setting {
            Setting::Font(setting) => self.fonts.apply(setting),
            Setting::Align(align) => self.align = Some(align),
            Setting::VAlign(valign) => self.valign = valign,
            Setting::Distribution(distribution) => self.distribution = distribution,
            Setting::Spacing(spacing) => self.line_spacing = spacing,
            Setting::Gap(gap) => self.line_gap = gap,
            Setting::VBox(vbox) => self.vbox = vbox,
            Setting::VMargin(vmargin) => self.vmargin = vmargin,
            Setting::TightLines(tight) => self.tight_lines = tight,
            Setting::MaxLen(length) => self.max_len = length,
            Setting::MaxFontSize(size) => self.max_font_size = size,
            Setting::MinFontSize(size) => self.min_font_size = Some(size),
            Setting::FixedLen(length) => self.fixed_len = length,
            Setting::Wrap(wrap) => self.wrap = wrap,
            Setting::Rotate(rotate) => self.rotate = rotate,
            Setting::RotateRepeat(repeat) => self.rotate_repeat = repeat,
            Setting::Angle(angle) => self.angle = angle,
            Setting::Flag(flag) => self.flag = flag,
            Setting::FoldMarks(marks) => self.fold_marks = marks,
            Setting::CableDiameter(diameter) => self.cable_diameter = diameter,
            Setting::Invert(invert) => self.invert = invert,
            Setting::Upright(upright) => self.upright = upright,
            Setting::ColumnGap(gap) => self.column_gap = gap,
            Setting::DrawViewBox(area) => self.draw_viewbox = area,
            Setting::DrawStroke(stroke) => self.draw_stroke = Some(stroke),
            Setting::DrawFill(fill) => self.draw_fill = fill,
            Setting::ImageThreshold(percent) => self.image_threshold = Some(percent),
            Setting::Dither(dither) => self.dither = dither,
            Setting::Frame(style) => self.frame = style,
            Setting::FrameStroke(stroke) => self.frame_stroke = Some(stroke),
            Setting::Ligatures(ligatures) => self.ligatures = ligatures,
            Setting::Direction(direction) => self.direction = direction,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_lay_03_limits() {
        let mut v = JobSettings::default();
        assert_eq!(v.min_size(), FontSize::points(4));
        assert_eq!(v.size_conflict(), None);
        v.apply(Setting::MaxFontSize(Some(FontSize::points(3))));
        // V31 also with the default minimum
        assert_eq!(
            v.size_conflict(),
            Some((FontSize::points(4), FontSize::points(3)))
        );
        v.apply(Setting::MinFontSize(FontSize::points(3)));
        assert_eq!(v.size_conflict(), None);
        v.apply(Setting::MaxFontSize(None));
        assert_eq!(v.max_font_size, None);
        // V16
        v.apply(Setting::Wrap(true));
        assert!(v.wrap_without_length());
        v.apply(Setting::MaxLen(Some(Length::mm(30))));
        assert!(!v.wrap_without_length());
        v.apply(Setting::MaxLen(None));
        // V32
        v.apply(Setting::FixedLen(Some(Length::mm(20))));
        assert!(!v.length_conflict());
        v.apply(Setting::MaxLen(Some(Length::mm(30))));
        assert!(v.length_conflict());
        v.apply(Setting::FixedLen(None));
        assert!(!v.length_conflict());
    }
}
