// SPDX-License-Identifier: GPL-3.0-only
//! Text blocks (FR-TXT-04…06): shaping with `swash`, outlines and hinting with `skrifa`,
//! rasterization with `zeno`, font size search and line layout.
//!
//! Coordinates follow libgd: the origin is the start of the baseline, y grows downwards. A
//! [`TextBox`] is the bounding rectangle of the inked pixels of a string drawn at the origin.

mod engine;
mod face;
mod glyph;
mod message;

use std::ops::Div;
use std::rc::Rc;

use crate::bitmap::Bitmap;
use crate::block::{LaidOut, Lines, Place, render_block};
use crate::compose::{RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::line::LineFont;
use crate::resolution::Resolution;
use crate::settings::{FontSettings, JobSettings};
use crate::vertical::Measures;
use crate::words::named;

pub use engine::{
    DEFAULT_TEXT_THRESHOLD, DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION, MAX_TEXT_THRESHOLD,
    MEASURE_SUFFIX, SizedFace, TextBox, TextEngine, coverage_threshold, text_threshold,
};
pub(crate) use engine::{FormulaGlyph, LARGEST_FONT_SIZE};
pub(crate) use face::SymbolSource;
pub use face::{Face, Ligatures};
pub use message::{Excess, LengthLimit, TextError, TextEvent};

/// Smallest font size in whole points tried by the automatic search (FR-TXT-04).
pub const MIN_FONT_SIZE: u32 = 4;

/// Alignment of the lines of a text block (FR-TXT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// Left (default).
    #[default]
    Left,
    /// Centered.
    Center,
    /// Right.
    Right,
}

impl Align {
    /// Where something starts that leaves `free` columns, an odd one at the end if centered;
    /// negative if it is longer than its space.
    pub(crate) fn offset<T: From<u8> + Div<Output = T>>(self, free: T) -> T {
        match self {
            Self::Left => T::from(0),
            Self::Center => free / T::from(2),
            Self::Right => free,
        }
    }
}

named!(Align {
    "left" => Left,
    "center" => Center,
    "right" => Right,
});

/// Parameters of a text block.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle<'a> {
    /// Tape width in pixels.
    pub print_width: u32,
    /// Render resolution (FR-PRN-07).
    pub resolution: Resolution,
    /// `-a`.
    pub align: Align,
    /// `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` (FR-TXT-07).
    pub settings: &'a JobSettings,
    /// `--measure-extra`: added to the measuring text with `--vbox measure` (Q-141).
    pub measure_extra: &'a str,
    /// `-f`: errors of a block that does not fit become warnings (FR-CLI-14).
    pub force: bool,
    /// The image is exactly as high as the block at the chosen size (FR-TXT-07:
    /// `(lines − 1) · P + h`, no free space), with the ink outside of the boxes of `--vbox font` and
    /// `cap`; `print_width` then only limits the automatic font
    /// size. For the unrotated block of `-r` and `--rotate-repeat` (FR-LAY-06, Q-147 (2)).
    pub compact: bool,
}

/// A line of a text block without Markdown and its face.
pub(crate) struct Row {
    pub text: String,
    pub font: LineFont,
}

/// A rendered text block.
#[derive(Debug)]
pub(crate) struct Rendered {
    pub bitmap: Bitmap,
    /// The automatic font size; `None` if no line has it.
    pub size: Option<FontSize>,
}

impl Rendered {
    pub fn new(bitmap: Bitmap, size: Option<FontSize>) -> Self {
        Self { bitmap, size }
    }

    /// The block with another image, e.g. turned.
    pub fn map(self, change: impl FnOnce(Bitmap) -> Bitmap) -> Self {
        Self {
            bitmap: change(self.bitmap),
            size: self.size,
        }
    }
}

/// Renders a text block without sections to an image of height `print_width` (FR-TXT-04,
/// FR-TXT-05, FR-TXT-07).
///
/// # Errors
/// [`RenderError::Text`] if no font size fits, the block is too high or lines overlap.
pub(crate) fn render_text(
    engine: &mut TextEngine,
    rows: &[Row],
    style: &TextStyle,
    events: &mut Vec<RenderEvent>,
) -> Result<Rendered, RenderError> {
    let extra = style.settings.measuring_extra(style.measure_extra);
    let mut lines = Rows {
        engine,
        events,
        lines: rows,
        suffix: format!("{MEASURE_SUFFIX}{extra}"),
        resolution: style.resolution,
    };
    render_block(&mut lines, style)
}

/// Lines of plain text.
struct Rows<'a> {
    engine: &'a mut TextEngine,
    events: &'a mut Vec<RenderEvent>,
    lines: &'a [Row],
    /// The end of every measuring text.
    suffix: String,
    resolution: Resolution,
}

impl Lines for Rows<'_> {
    /// The left edge of the ink.
    type Content = i32;

    fn fonts(&self) -> Vec<Rc<FontSettings>> {
        let font = |row: &Row| Rc::clone(&row.font.settings);
        self.lines.iter().map(font).collect()
    }

    fn events(&mut self) -> &mut Vec<RenderEvent> {
        self.events
    }

    fn measures(&mut self, size: FontSize) -> Vec<Measures> {
        let (lines, resolution) = (self.lines, self.resolution);
        let fonts: Vec<&LineFont> = lines.iter().map(|row| &row.font).collect();
        self.engine
            .line_measures(&fonts, size, resolution, |engine, same, font| {
                let text = |&index: &usize| {
                    let text = format!("{}{}", lines[index].text, self.suffix);
                    engine.measure(font, &text)
                };
                same.iter().map(text).collect()
            })
    }

    fn boxes(&mut self, size: FontSize) -> Result<Vec<Option<TextBox>>, RenderError> {
        let measure = |row: &Row| {
            let font = row.font.at(size, self.resolution);
            self.engine.measure(font, &row.text)
        };
        Ok(self.lines.iter().map(measure).collect())
    }

    fn lay_out(
        &mut self,
        _index: usize,
        _size: FontSize,
        text: Option<TextBox>,
        _image_height: i64,
    ) -> Result<LaidOut<i32>, RenderError> {
        Ok(LaidOut {
            content: text.map_or(0, |ink| ink.left),
            width: text.map_or(0, |ink| ink.width()),
            image_height: None,
        })
    }

    #[allow(clippy::cast_possible_truncation)]
    fn draw(&mut self, target: &mut Bitmap, left: &i32, place: &Place) {
        let row = &self.lines[place.index];
        self.engine.draw(
            row.font.at(place.size, self.resolution),
            &row.text,
            target,
            (place.x - left, place.baseline as i32),
        );
    }
}

#[cfg(test)]
mod tests {
    use skrifa::MetadataProvider;

    use super::engine::pixel_size;
    use super::*;
    use crate::embedded::{self, RobotoStyle};
    use crate::font::{FontProvider, FontSpec, SystemFonts};

    const DPI_180: Resolution = Resolution::square(180);

    fn roboto() -> Face {
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        Face::new(fonts.load(&FontSpec::parse("Roboto").unwrap()).unwrap()).unwrap()
    }

    fn style(print_width: u32) -> TextStyle<'static> {
        TextStyle {
            print_width,
            resolution: Resolution::square(180),
            align: Align::Left,
            settings: Box::leak(Box::default()),
            measure_extra: "",
            force: false,
            compact: false,
        }
    }

    /// Lines in Roboto at `size`.
    fn rows(lines: &[&str], size: FontSize) -> Vec<Row> {
        let font = Rc::new(FontSettings {
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            symbol_fonts: crate::SymbolFonts::default(),
            size,
        });
        let row = |line: &&str| Row {
            text: (*line).to_owned(),
            font: LineFont {
                settings: Rc::clone(&font),
                face: roboto(),
            },
        };
        lines.iter().map(row).collect()
    }

    #[test]
    fn fr_plt_03_symbols_of_the_readme() {
        // Q-213: Roboto and the embedded fonts have all characters the README shows
        let roboto = roboto();
        let symbols = "°µΩ±×÷≈≠≤≥∞√²³½¼¾‰αβγδλπφΔΣΦ€£¥§©®™•·…–—„“«»←↑→↓↔↕↗↘↙↖⇄↻↺➜▲▼◀▶●○■□◆◇★☆\
                       ✓✔✗✘☐☑☒⚠⚡☢☣☠⚙⌂⌀∿☎✉♻♥❄☀✂♀♂⌘⌥⇧⏎⏻⏼🔒⏚⎓";
        for symbol in symbols.chars() {
            assert!(roboto.supplying(symbol).is_some(), "{symbol}");
        }
        // the font itself comes first; ASCII and unknown characters are not replaced
        assert!(std::ptr::eq(
            roboto.supplying('µ').unwrap(),
            &raw const roboto
        ));
        assert!(roboto.supplying('\u{7}').is_none() && roboto.supplying('一').is_none());
        let parts: Vec<&str> = roboto.parts("a→⇄ 一b✓").iter().map(|part| part.1).collect();
        assert_eq!(parts, ["a", "→⇄", " 一b", "✓"]);
    }

    /// The faces of `text` and the parts of it they set.
    fn parts_of<'a>(face: &'a Face, text: &'a str) -> Vec<(*const Face, &'a str)> {
        let parts = face.parts(text).into_iter();
        parts.map(|(face, part)| (&raw const *face, part)).collect()
    }

    /// The number of glyphs of `text` with ink.
    fn glyphs(face: &Face, text: &str) -> usize {
        let mut count = 0;
        let size = FontSize::points(20);
        TextEngine::new().for_each_glyph(face.at(size, DPI_180), text, |_, _, _| count += 1);
        count
    }

    #[test]
    fn fr_txt_03_emoji() {
        // Q-215: after the fonts for symbols, so that `🔒` stays as it was
        let roboto = roboto();
        let emoji: *const Face = embedded::emoji_face().unwrap();
        for character in "✅❌➕🔋🔌💡🔧🔑📞🚫🚿🛒🔥💧😀🙂".chars() {
            assert!(
                std::ptr::eq(roboto.supplying(character).unwrap(), emoji),
                "{character}"
            );
        }
        for character in ['🔒', '⚠', '✔', '→'] {
            assert!(!std::ptr::eq(roboto.supplying(character).unwrap(), emoji));
        }
    }

    #[test]
    fn fr_txt_03_glyphs_only_in_color() {
        // Q-218: they have no outline, so they count as missing; a space has neither
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/TestColor.ttf"
        );
        let mut fonts = SystemFonts::from_paths([] as [&str; 0]);
        let color = Face::new(fonts.load(&FontSpec::parse(file).unwrap()).unwrap()).unwrap();
        assert!(color.glyph_id('🔋').is_none());
        assert!(color.glyph_id('✓').is_some() && color.glyph_id(' ').is_some());
        assert!(std::ptr::eq(
            color.supplying('🔋').unwrap(),
            embedded::emoji_face().unwrap()
        ));
    }

    #[test]
    fn fr_txt_03_composed_emoji() {
        // Q-216: one glyph each, also with skin tones, tags and characters other fonts have
        let roboto = roboto();
        for sequence in [
            "👨\u{200d}👩\u{200d}👧",
            "👩🏽\u{200d}🔧",
            "❤\u{fe0f}\u{200d}🔥",
            "🏳\u{fe0f}\u{200d}🌈",
            "🧑🏻\u{200d}🤝\u{200d}🧑🏿",
            "🤷\u{200d}♂\u{fe0f}",
            "🇨🇭",
            "🏴\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
        ] {
            assert_eq!(glyphs(&roboto, sequence), 1, "{sequence}");
            let text = format!("a{sequence}b");
            let parts = parts_of(&roboto, &text);
            let emoji: *const Face = embedded::emoji_face().unwrap();
            assert_eq!(parts[1], (emoji, sequence));
            assert_eq!(parts.len(), 3, "{sequence}");
            assert_eq!(roboto.missing(&text).count(), 0);
        }
        // a joiner between other characters does not put them in the font for emoji
        assert_eq!(glyphs(&roboto, "→\u{200d}→"), 2);
        assert_eq!(glyphs(&roboto, "一\u{200d}一"), 2);
    }

    #[test]
    fn fr_txt_03_skin_tones() {
        // Q-216: left out after an emoji, also after a variation selector
        let roboto = roboto();
        for (given, same) in [("👍🏽", "👍"), ("👋🏿", "👋"), ("☝\u{fe0f}🏻", "☝")]
        {
            assert_eq!(parts_of(&roboto, given), parts_of(&roboto, same));
            assert_eq!(roboto.missing(given).count(), 0);
        }
        // on its own or after a letter it is a character
        assert_eq!(glyphs(&roboto, "🏽"), 1);
        assert_eq!(glyphs(&roboto, "a🏽"), 2);
    }

    #[test]
    fn fr_txt_03_roboto_for_roboto_mono() {
        // Q-217: in the weight and slant of the text, also for a file; only for Roboto Mono
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fonts/RobotoMono-BoldItalic.ttf"
        );
        for (name, bold, italic) in [
            ("Roboto Mono", false, false),
            ("Roboto Mono:bold", true, false),
            ("Roboto Mono:italic", false, true),
            ("Roboto Mono:bold:italic", true, true),
            (file, true, true),
        ] {
            let mono = Face::new(fonts.load(&FontSpec::parse(name).unwrap()).unwrap()).unwrap();
            let style = RobotoStyle::new(if bold { 700.0 } else { 400.0 }, italic);
            let expected: *const Face = embedded::roboto_face(style).unwrap();
            for character in ['₂', '⁵', '℃', '⅓', '₹'] {
                assert!(mono.glyph_id(character).is_none());
                let supplying = mono.supplying(character).unwrap();
                assert!(std::ptr::eq(supplying, expected), "{name} {character}");
            }
        }
        assert_eq!(roboto().roboto, None);
        assert_eq!(embedded::emoji_face().unwrap().roboto, None);
    }

    #[test]
    fn fr_txt_04_measure_grows_with_size() {
        let face = roboto();
        let mut engine = TextEngine::new();
        let mut measure =
            |text, points| engine.measure(face.at(FontSize::points(points), DPI_180), text);
        let (small, large) = (measure("Hg", 10).unwrap(), measure("Hg", 20).unwrap());
        assert!(small.height() > 0 && large.height() > small.height());
        assert!(
            small.top < 0 && small.bottom > 0,
            "descender below the baseline: {small:?}"
        );
        // D16: no ink is no box
        assert_eq!((measure("", 10), measure(" ", 10)), (None, None));
    }

    #[test]
    fn fr_txt_04_font_size_search() {
        let face = roboto();
        let mut engine = TextEngine::new();
        let size = engine.find_font_size(&face, "Hallo", 76, DPI_180).unwrap();
        let text = format!("Hallo{MEASURE_SUFFIX}");
        assert!(
            engine
                .measure(face.at(size, DPI_180), &text)
                .unwrap()
                .height()
                <= 76
        );
        let next = FontSize::centi_points(size.as_centi_points() + 10);
        assert!(
            engine
                .measure(face.at(next, DPI_180), &text)
                .unwrap()
                .height()
                > 76
        );
        assert_eq!(engine.find_font_size(&face, "Hallo", 3, DPI_180), None);
    }

    #[test]
    fn fr_txt_04_minimum_over_lines_and_events() {
        let mut events = Vec::new();
        let image = render_text(
            &mut TextEngine::new(),
            &rows(&["a", "b"], FontSize::AUTOMATIC),
            &style(76),
            &mut events,
        )
        .unwrap()
        .bitmap;
        assert_eq!(image.height(), 76);
        assert!(matches!(
            events.as_slice(),
            [RenderEvent::Text(TextEvent::ChoosingFontSize(_))]
        ));
    }

    #[test]
    fn fr_txt_04_not_found_messages() {
        // M11.1, Q-135: one line keeps the message of the C version
        assert_eq!(
            TextError::not_found(1, 76).to_string(),
            "could not estimate needed font size"
        );
        assert_eq!(
            TextError::not_found(5, 76).to_string(),
            "5 lines do not fit on a tape of 76 px"
        );
    }

    #[test]
    fn fr_txt_05_too_large() {
        let error = render_text(
            &mut TextEngine::new(),
            &rows(&["Hg", "Hg"], FontSize::points(40)),
            &style(76),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Font size 40 too large for 2 lines");
    }

    #[test]
    fn fr_txt_05_length_is_widest_line_and_alignment() {
        let mut engine = TextEngine::new();
        let lines = rows(&["i", "WWWW"], FontSize::AUTOMATIC);
        for align in [Align::Left, Align::Center, Align::Right] {
            let image = render_text(
                &mut engine,
                &lines,
                &TextStyle { align, ..style(76) },
                &mut Vec::new(),
            )
            .unwrap()
            .bitmap;
            // first line: columns with ink in the upper half
            let ink: Vec<u32> = (0..image.width())
                .filter(|&x| (0..38).any(|y| image.get(x, y)))
                .collect();
            let (first, last) = (ink[0], ink[ink.len() - 1]);
            match align {
                Align::Left => assert!(first <= 1, "{first}"),
                Align::Right => assert!(last + 2 >= image.width(), "{last}"),
                Align::Center => {
                    let middle = u32::midpoint(first, last);
                    assert!(middle.abs_diff(image.width() / 2) <= 2, "{middle}");
                }
            }
        }
    }

    fn face(name: &str) -> Face {
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        Face::new(fonts.load(&FontSpec::parse(name).unwrap()).unwrap()).unwrap()
    }

    /// `text` drawn at the baseline (10, 40) of a 400 × 60 bitmap.
    fn drawn(engine: &mut TextEngine, face: &Face, text: &str, resolution: Resolution) -> Bitmap {
        let mut bitmap = Bitmap::new(400, 60);
        engine.draw(
            face.at(FontSize::points(9), resolution),
            text,
            &mut bitmap,
            (10, 40),
        );
        bitmap
    }

    fn dots(bitmap: &Bitmap) -> usize {
        (0..bitmap.height())
            .flat_map(|y| (0..bitmap.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| bitmap.get(x, y))
            .count()
    }

    #[test]
    fn fr_txt_06_coverage_threshold() {
        let high = Resolution::high(180);
        // Only the default depends on the resolution; a given value applies unchanged.
        assert_eq!(coverage_threshold(None, DPI_180), 112);
        assert_eq!(coverage_threshold(None, high), 92);
        for resolution in [DPI_180, high] {
            assert_eq!(coverage_threshold(Some(44), resolution), 112);
            assert_eq!(coverage_threshold(Some(100), resolution), 255);
            assert_eq!(coverage_threshold(Some(1), resolution), 3);
            assert_eq!(coverage_threshold(Some(0), resolution), 3);
        }
        assert_eq!(text_threshold(None, DPI_180), DEFAULT_TEXT_THRESHOLD);
        assert_eq!(
            text_threshold(None, high),
            DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION
        );
        assert_eq!(text_threshold(Some(30), high), 30);
    }

    #[test]
    fn fr_txt_06_lower_threshold_is_heavier() {
        let face = roboto();
        let counts: Vec<usize> = [20, DEFAULT_TEXT_THRESHOLD, 80]
            .into_iter()
            .map(|threshold| {
                let mut engine = TextEngine::with_threshold(Some(threshold));
                dots(&drawn(&mut engine, &face, "Hallo Welt", DPI_180))
            })
            .collect();
        assert!(counts[0] > counts[1] && counts[1] > counts[2], "{counts:?}");
        assert_eq!(
            dots(&drawn(&mut TextEngine::new(), &face, "Hallo Welt", DPI_180)),
            counts[1]
        );
    }

    #[test]
    fn fr_txt_06_glyphs_start_on_whole_dots() {
        // Every `l` gets the same dots: the origins are rounded, the advances are not.
        let face = roboto();
        let bitmap = drawn(&mut TextEngine::new(), &face, "llllllll", DPI_180);
        let columns: Vec<u32> = (0..bitmap.width())
            .filter(|&x| (0..bitmap.height()).any(|y| bitmap.get(x, y)))
            .collect();
        let mut stems = Vec::new();
        for &x in &columns {
            match stems.last_mut() {
                Some((_, end)) if *end + 1 == x => *end = x,
                _ => stems.push((x, x)),
            }
        }
        assert_eq!(stems.len(), 8, "{stems:?}");
        assert!(stems.iter().all(|(a, b)| b - a == stems[0].1 - stems[0].0));
    }

    #[test]
    fn fr_txt_06_integer_pixel_size_with_instructions() {
        // Both set head flags bit 3; only Roboto Mono has TrueType instructions (FreeType does
        // the same: the automatic hinter keeps the exact size).
        for (name, expected) in [("Roboto", 22.5), ("Roboto Mono", 23.0)] {
            let face = face(name);
            let font = face.outline_font().unwrap();
            let size = pixel_size(
                &font,
                &font.outline_glyphs(),
                FontSize::points(9).to_px(180),
            );
            assert!((size - expected).abs() < f32::EPSILON, "{name}: {size}");
        }
    }

    #[test]
    fn fr_txt_06_measure_matches_the_drawing() {
        let face = roboto();
        let mut engine = TextEngine::new();
        for resolution in [DPI_180, Resolution::high(180)] {
            let bitmap = drawn(&mut engine, &face, "Hg@", resolution);
            let ink: Vec<(u32, u32)> = (0..bitmap.height())
                .flat_map(|y| (0..bitmap.width()).map(move |x| (x, y)))
                .filter(|&(x, y)| bitmap.get(x, y))
                .collect();
            let bounds = engine.measure(face.at(FontSize::points(9), resolution), "Hg@");
            let left = ink.iter().map(|p| p.0).min().unwrap();
            let right = ink.iter().map(|p| p.0).max().unwrap() + 1;
            let top = ink.iter().map(|p| p.1).min().unwrap();
            let bottom = ink.iter().map(|p| p.1).max().unwrap() + 1;
            #[allow(clippy::cast_possible_wrap)]
            let drawn_box = TextBox {
                left: left as i32 - 10,
                top: top as i32 - 40,
                right: right as i32 - 10,
                bottom: bottom as i32 - 40,
            };
            assert_eq!(bounds, Some(drawn_box), "{resolution:?}");
        }
    }

    #[test]
    fn fr_txt_06_ligatures() {
        // Q-202: Roboto has fi, ffi, fl, ffl in `liga` and ff, st in `dlig`
        let standard = face("Roboto");
        let all = face("Roboto").with_ligatures(Ligatures::All);
        let mut engine = TextEngine::new();
        let mut same = |a: (&Face, &str), b: (&Face, &str)| {
            drawn(&mut engine, a.0, a.1, DPI_180) == drawn(&mut engine, b.0, b.1, DPI_180)
        };
        for (text, separate) in [("ff", "f\u{200c}f"), ("st", "s\u{200c}t")] {
            assert!(same((&standard, text), (&standard, separate)), "{text}");
            assert!(!same((&all, text), (&standard, text)), "{text}");
            assert!(same((&all, separate), (&standard, text)), "{text}");
        }
        for (text, separate) in [("fi", "f\u{200c}i"), ("fl", "f\u{200c}l")] {
            assert!(!same((&standard, text), (&standard, separate)), "{text}");
            assert!(same((&all, text), (&standard, text)), "{text}");
        }
        // a font without ligatures
        let mono = face("Roboto Mono");
        let mono_all = face("Roboto Mono").with_ligatures(Ligatures::All);
        assert!(same((&mono_all, "ffst"), (&mono, "ffst")));
    }

    #[test]
    fn fr_cli_04_align_values() {
        // the CLI completes abbreviations (Q-187)
        assert_eq!(Align::parse("c"), None);
        assert_eq!(Align::parse("center"), Some(Align::Center));
        assert_eq!(Align::parse("right"), Some(Align::Right));
        assert_eq!(Align::parse("left"), Some(Align::Left));
        assert_eq!(Align::parse("Center"), None);
    }
}
