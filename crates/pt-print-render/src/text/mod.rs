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

use std::rc::Rc;

use crate::bitmap::Bitmap;
use crate::font_size::FontSize;
use crate::line::LineFont;
use crate::resolution::Resolution;
use crate::vertical::{Frame, LineInk, Measures, Problems, VBox, Vertical};
use crate::words::named;
use crate::{line, vertical};
use engine::SEARCH_STEP;

pub use engine::{
    DEFAULT_TEXT_THRESHOLD, DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION, MAX_TEXT_THRESHOLD,
    MEASURE_SUFFIX, TextBox, TextEngine, coverage_threshold, text_threshold,
};
pub(crate) use face::SymbolSource;
pub use face::{Face, Ligatures};
pub use message::{TextError, TextEvent};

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
    pub vertical: Vertical,
    /// `--measure-extra`: added to the measuring text with `--vbox measure` (Q-141).
    pub measure_extra: &'a str,
    /// `-f`: errors of a block that does not fit become warnings (FR-CLI-14).
    pub force: bool,
    /// The image is exactly as high as the block at the chosen size (FR-TXT-07:
    /// `(lines − 1) · P + h`, no free space); `print_width` then only limits the automatic font
    /// size. For the unrotated block of `-r` and `--rotate-repeat` (FR-LAY-06, Q-147 (2)).
    pub compact: bool,
}

/// A line of a text block without Markdown and its face.
pub(crate) struct Row {
    pub text: String,
    pub font: Rc<LineFont>,
    pub face: Face,
}

pub(super) fn fonts_of(rows: &[Row]) -> Vec<Rc<LineFont>> {
    rows.iter().map(|row| Rc::clone(&row.font)).collect()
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

/// Renders a text block to an image of height `print_width` (FR-TXT-04, FR-TXT-05, FR-TXT-07).
///
/// # Errors
/// [`TextError`] if no font size fits, the block is too high or lines overlap.
pub(crate) fn render_text(
    engine: &mut TextEngine,
    rows: &[Row],
    style: &TextStyle,
    events: &mut Vec<TextEvent>,
) -> Result<Rendered, TextError> {
    let count = rows.len().max(1);
    let fonts = fonts_of(rows);
    let print_width = i64::from(style.print_width);
    let across = style.resolution.across;
    let texts: Vec<String> = rows
        .iter()
        .map(|row| {
            format!(
                "{}{MEASURE_SUFFIX}{}",
                row.text,
                style.vertical.measuring_extra(style.measure_extra)
            )
        })
        .collect();
    let not_found = || TextError::not_found(count, style.print_width);
    if !line::is_automatic(&fonts) {
        let size = line::largest(&fonts, FontSize::AUTOMATIC);
        events.extend(line::size_events(&fonts, size));
        let bitmap = render_forced(engine, rows, &texts, style, size, events)?;
        return Ok(Rendered::new(bitmap, None));
    }
    if rows.is_empty() {
        return Err(not_found());
    }
    // FR-TXT-07: the largest size at which all lines fit with the minimum distance; with the
    // defaults the rule of FR-TXT-04.
    let mut size = engine
        .find_size(
            print_width,
            style.vertical.min_size(),
            style.vertical.max_font_size,
            |engine, size| {
                let measures = engine.measures(rows, &texts, size, style.resolution);
                style.vertical.block_height(&measures, across)
            },
        )
        .ok_or_else(not_found)?;
    let shrinks = style.vertical.shrinks() || line::is_mixed(&fonts);
    if !shrinks {
        events.extend(line::size_events(&fonts, size));
    }
    loop {
        match render_lines(engine, rows, &texts, style, size, &mut Problems::strict()) {
            Ok(bitmap) => {
                if shrinks {
                    events.extend(line::size_events(&fonts, size));
                }
                return Ok(Rendered::new(bitmap, Some(size)));
            }
            // `font`, `cap`, lines of different sizes: smaller until the ink fits (Q-128, Q-139,
            // Q-214)
            Err(error) if shrinks && style.vertical.shrinkable(&error) => {
                match smaller(size, style.vertical.min_size()) {
                    Some(next) => size = next,
                    // `-f`: at 4 pt with warnings (FR-CLI-14)
                    None if style.force => break,
                    None => return Err(not_found()),
                }
            }
            Err(error) if style.force && vertical::forceable(&error) => break,
            Err(error) => return Err(error),
        }
    }
    if shrinks {
        events.extend(line::size_events(&fonts, size));
    }
    let bitmap = render_forced(engine, rows, &texts, style, size, events)?;
    Ok(Rendered::new(bitmap, Some(size)))
}

/// [`render_lines`] at `size`, with `-f` turning the errors of FR-CLI-14 into
/// [`TextEvent::Forced`].
fn render_forced(
    engine: &mut TextEngine,
    rows: &[Row],
    texts: &[String],
    style: &TextStyle,
    size: FontSize,
    events: &mut Vec<TextEvent>,
) -> Result<Bitmap, TextError> {
    let mut problems = Problems::new(style.force);
    let bitmap = render_lines(engine, rows, texts, style, size, &mut problems)?;
    events.extend(problems.into_found().into_iter().map(TextEvent::Forced));
    Ok(bitmap)
}

/// The next smaller automatic size, 0.1 pt less; `None` below `min`, the smallest size
/// (FR-TXT-04, `--min-font-size`).
pub(crate) fn smaller(size: FontSize, min: FontSize) -> Option<FontSize> {
    let next = size.as_centi_points().checked_sub(SEARCH_STEP)?;
    (next >= min.as_centi_points()).then_some(FontSize::centi_points(next))
}

/// The height of the image of a block: `print_width`, with [`TextStyle::compact`] the height of
/// the block at the measures of its lines (at least 1).
fn frame_height(style: &TextStyle, measures: &[Measures]) -> u32 {
    if !style.compact {
        return style.print_width;
    }
    let height = style
        .vertical
        .block_height(measures, style.resolution.across);
    u32::try_from(height.max(1)).unwrap_or(u32::MAX)
}

/// Lays out and draws the lines at the automatic size `size` (FR-TXT-05, FR-TXT-07).
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation
)]
fn render_lines(
    engine: &mut TextEngine,
    rows: &[Row],
    texts: &[String],
    style: &TextStyle,
    size: FontSize,
    problems: &mut Problems,
) -> Result<Bitmap, TextError> {
    let fonts = fonts_of(rows);
    let across = style.resolution.across;
    let boxes: Vec<TextBox> = rows
        .iter()
        .map(|row| {
            engine.measure(
                &row.face,
                &row.text,
                row.font.size_at(size),
                style.resolution,
            )
        })
        .collect();
    let length = boxes.iter().map(TextBox::width).max().unwrap_or(0).max(0);
    let heights = line::by_font(&fonts, |same| {
        let heights = same.iter().map(|&index| boxes[index].height());
        i64::from(heights.max().unwrap_or(0))
    });
    let measures = engine.measures(rows, texts, size, style.resolution);
    let height = frame_height(style, &measures);
    let print_width = i64::from(height);
    let inks: Vec<LineInk> = boxes
        .iter()
        .zip(measures.iter().zip(&heights))
        .map(|(bounds, (measures, max_height))| {
            let (top, bottom) = (i64::from(bounds.top), i64::from(bounds.bottom));
            match style.vertical.box_edges(measures) {
                None => LineInk::ink(top, bottom, bottom - measures.z_bottom, *max_height),
                Some((box_top, _)) => LineInk {
                    top,
                    bottom,
                    box_top,
                },
            }
        })
        .collect();
    let too_large = || TextError::TooLarge {
        size: line::largest(&fonts, size),
        lines: rows.len().max(1),
    };
    let placement = vertical::place_with(
        &style.vertical,
        &inks,
        &Frame::new(&style.vertical, print_width, &measures, &heights, across),
        too_large(),
        problems,
    )?;
    if style.vertical.vbox != VBox::Ink && !vertical::ink_fits(&placement, &inks, print_width) {
        problems.report(too_large())?;
    }

    let mut bitmap = Bitmap::new(length as u32, height);
    let overlap = style.vertical.may_overlap(&measures, across);
    let mut separate = Vec::new();
    for ((row, bounds), baseline) in rows.iter().zip(&boxes).zip(&placement.baselines) {
        let align_offset = match style.align {
            Align::Left => 0,
            Align::Center => (length - bounds.width()) / 2,
            Align::Right => length - bounds.width(),
        };
        let target = if overlap {
            separate.push(Bitmap::new(length as u32, height));
            separate.last_mut().unwrap_or(&mut bitmap)
        } else {
            &mut bitmap
        };
        engine.draw(
            &row.face,
            target,
            -bounds.left + align_offset,
            *baseline as i32,
            &row.text,
            row.font.size_at(size),
            style.resolution,
        );
    }
    vertical::join_lines_with(&mut bitmap, &separate, problems)?;
    Ok(bitmap)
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
            vertical: Vertical::default(),
            measure_extra: "",
            force: false,
            compact: false,
        }
    }

    /// Lines in Roboto at `size`.
    fn rows(lines: &[&str], size: FontSize) -> Vec<Row> {
        let font = Rc::new(LineFont {
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            symbol_fonts: crate::SymbolFonts::default(),
            size,
        });
        let row = |line: &&str| Row {
            text: (*line).to_owned(),
            font: Rc::clone(&font),
            face: roboto(),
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
        TextEngine::new().for_each_glyph(face, text, size, DPI_180, |_, _, _| count += 1);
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
        let small = engine.measure(&face, "Hg", FontSize::points(10), DPI_180);
        let large = engine.measure(&face, "Hg", FontSize::points(20), DPI_180);
        assert!(small.height() > 0 && large.height() > small.height());
        assert!(
            small.top < 0 && small.bottom > 0,
            "descender below the baseline: {small:?}"
        );
        assert_eq!(
            engine.measure(&face, "", FontSize::points(10), DPI_180),
            TextBox::default()
        );
        assert_eq!(
            engine
                .measure(&face, " ", FontSize::points(10), DPI_180)
                .width(),
            0
        );
    }

    #[test]
    fn fr_txt_04_font_size_search() {
        let face = roboto();
        let mut engine = TextEngine::new();
        let size = engine.find_font_size(&face, "Hallo", 76, DPI_180).unwrap();
        let text = format!("Hallo{MEASURE_SUFFIX}");
        assert!(engine.measure(&face, &text, size, DPI_180).height() <= 76);
        let next = FontSize::centi_points(size.as_centi_points() + 10);
        assert!(engine.measure(&face, &text, next, DPI_180).height() > 76);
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
            [TextEvent::ChoosingFontSize(_)]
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
            face,
            &mut bitmap,
            10,
            40,
            text,
            FontSize::points(9),
            resolution,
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
            let bounds = engine.measure(&face, "Hg@", FontSize::points(9), resolution);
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
            assert_eq!(bounds, drawn_box, "{resolution:?}");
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
