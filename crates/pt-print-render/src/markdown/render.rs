// SPDX-License-Identifier: GPL-3.0-only
//! Rendering of a Markdown text block (FR-MD-04…07): font size, line layout, style variants,
//! code font, underline, strikethrough, rules and images.

use std::path::Path;
use std::rc::Rc;

use super::{Section, Style, is_rule, parse_line, parse_line_with_formulas};
use crate::bidi::{self, Direction};
use crate::bitmap::Bitmap;
use crate::block::{LaidOut, Lines, Place, Placed, render_block};
use crate::compose::{Context, LabelStyle, RenderError, RenderEvent};
use crate::font::{FontError, NamedFont};
use crate::font_size::FontSize;
use crate::image;
use crate::layout_option::LayoutOption;
use crate::line::{self, Line, LineFont};
use crate::literal::plain;
use crate::math::{Drawn, Formula, parse_plain};
use crate::numeric::extent;
use crate::resolution::Resolution;
use crate::settings::FontSettings;
use crate::text::{Face, MEASURE_SUFFIX, Rendered, TextBox, TextEngine, TextError, TextStyle};
use crate::vertical::{self, LineDistribution, Measures, Problems, VBox};

/// Errors of a Markdown text block.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MarkdownError {
    /// FR-MD-04.
    #[error("a horizontal rule must be placed between two lines of text")]
    RulePlacement,
    /// FR-MD-05: a URL other than `file://`.
    #[error("only local image paths are supported: {0}")]
    RemoteImage(String),
    /// FR-MD-05.
    #[error("could not load image '{0}'")]
    Image(String),
}

/// Prefix removed from image paths (FR-MD-05).
const FILE_PREFIX: &str = "file://";

/// Line thickness is `max_height / LINE_DIVISOR`, at least 1 px (FR-MD-06).
const LINE_DIVISOR: i64 = 15;

/// Character whose height is the x-height for strikethrough (FR-MD-06).
const X_HEIGHT_REFERENCE: &str = "x";

/// Which face a text run uses: code font or text font, bold, italic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Variant {
    code: bool,
    bold: bool,
    italic: bool,
}

impl Variant {
    fn of(style: Style) -> Self {
        Self {
            code: style.contains(Style::CODE),
            bold: style.contains(Style::BOLD),
            italic: style.contains(Style::ITALIC),
        }
    }

    /// The face of the variant with the fonts and ligatures of the text block.
    fn face(
        self,
        context: &mut Context<'_>,
        font: &FontSettings,
        style: &LabelStyle,
    ) -> Result<Face, RenderError> {
        context.face(
            &self.font(font)?,
            &font.symbol_fonts,
            style.settings.ligatures,
        )
    }

    /// `--font` or `--code-font`, in bold and in italic (FR-MD-06, FR-MD-07).
    fn font(self, font: &FontSettings) -> Result<NamedFont, FontError> {
        let regular = if self.code {
            NamedFont::code(&font.code_font)
        } else {
            NamedFont::text(&font.font)
        };
        Ok(regular?.with_styles(self.bold, self.italic))
    }
}

/// A section ready to draw.
enum Part {
    Text {
        text: String,
        style: Style,
        face: Face,
    },
    Image(Bitmap),
    Formula {
        drawn: Drawn,
        style: Style,
    },
}

/// What a line is measured with: its text as runs of one face each and its formulas, which all
/// stand on the baseline.
struct Measuring {
    runs: Vec<(Face, String)>,
    formulas: Vec<Rc<Formula>>,
}

impl Measuring {
    /// The ink relative to the baseline.
    fn bounds(
        &self,
        engine: &mut TextEngine,
        size: FontSize,
        resolution: Resolution,
    ) -> Option<TextBox> {
        let text = engine.measure_runs(&self.runs, size, resolution);
        self.formulas.iter().fold(text, |bounds, formula| {
            TextBox::join(bounds, formula.draw(engine, size, resolution).bounds())
        })
    }
}

/// A parsed line of a block.
#[derive(Debug)]
struct Parsed {
    sections: Vec<Section>,
    /// A horizontal rule stands after it (FR-MD-04).
    rule_after: bool,
    font: Rc<FontSettings>,
}

/// A line of a block with its font and what measures it.
struct SectionLine {
    parsed: Parsed,
    font: LineFont,
    measuring: Measuring,
}

struct Block<'a, 'c> {
    context: &'a mut Context<'c>,
    style: &'a LabelStyle,
    lines: Vec<SectionLine>,
}

/// A part of a line with its place in it.
struct SetPart {
    part: Part,
    advance: i32,
    /// The right edge of its ink.
    ink: i32,
}

/// Renders a text block made of sections, i.e. Markdown (FR-MD-01…07) or text with formulas
/// (FR-TEX-03), to an image of height `print_width` (FR-TXT-07); with `compact` as high as the
/// block ([`crate::text::TextStyle::compact`], FR-LAY-06).
///
/// # Errors
/// [`RenderError`] for rules in the wrong place, remote or unreadable images, fonts, font
/// sizes and overlapping lines.
pub(crate) fn render_sections(
    context: &mut Context<'_>,
    entries: &[Line],
    style: &LabelStyle,
    compact: bool,
) -> Result<Rendered, RenderError> {
    let parsed = parse_entries(entries, style.markdown, style.latex)?;
    check_direction(&parsed, style)?;
    // the regular fonts of all lines first: their errors come before those of the variants
    let mut fonts = Vec::with_capacity(parsed.len());
    for line in &parsed {
        fonts.push(context.line_font(&line.font, style.settings.ligatures)?);
    }
    let mut lines = Vec::with_capacity(parsed.len());
    for (parsed, font) in parsed.into_iter().zip(fonts) {
        lines.push(SectionLine {
            measuring: measuring(context, &parsed, style)?,
            parsed,
            font,
        });
    }
    let mut block = Block {
        context,
        style,
        lines,
    };
    let style = TextStyle {
        compact,
        ..style.text_style()
    };
    render_block(&mut block, &style)
}

/// Text from right to left is an error: the sections of a line are set from left to right
/// (FR-EXT-18, Q-237 (7)).
fn check_direction(lines: &[Parsed], style: &LabelStyle) -> Result<(), TextError> {
    let option = if style.markdown {
        LayoutOption::Markdown
    } else {
        LayoutOption::Latex
    };
    if style.settings.direction == Direction::Rtl {
        return Err(TextError::DirectionRtl { option });
    }
    let mut sections = lines.iter().flat_map(|line| &line.sections);
    let found = sections.find_map(|section| match section {
        Section::Text { text, .. } | Section::Formula { tex: text, .. } => {
            Some(text).filter(|text| bidi::has_rtl_letters(text))
        }
        Section::Image { .. } => None,
    });
    match found {
        Some(text) => Err(TextError::RightToLeft {
            text: text.trim().to_owned(),
            option,
        }),
        None => Ok(()),
    }
}

impl Lines for Block<'_, '_> {
    type Content = Vec<SetPart>;

    fn fonts(&self) -> Vec<Rc<FontSettings>> {
        let font = |line: &SectionLine| Rc::clone(&line.font.settings);
        self.lines.iter().map(font).collect()
    }

    fn events(&mut self) -> &mut Vec<RenderEvent> {
        self.context.events
    }

    /// Those of the regular face and of the measuring texts of all lines with the same font and
    /// size (FR-TXT-07, Q-214).
    fn measures(&mut self, size: FontSize) -> Vec<Measures> {
        let (lines, resolution) = (&self.lines, self.style.resolution);
        let fonts: Vec<&LineFont> = lines.iter().map(|line| &line.font).collect();
        self.context
            .engine
            .line_measures(&fonts, size, resolution, |engine, same, font| {
                let size = font.size;
                let text = |&index: &usize| lines[index].measuring.bounds(engine, size, resolution);
                same.iter().map(text).collect()
            })
    }

    /// Measured on the plain text in the regular variants (FR-MD-06, FR-TXT-05).
    fn boxes(&mut self, size: FontSize) -> Result<Vec<Option<TextBox>>, RenderError> {
        let mut boxes = Vec::with_capacity(self.lines.len());
        for SectionLine { parsed, .. } in &self.lines {
            let measuring = Measuring {
                runs: runs(self.context, parsed, self.style, |s| Variant {
                    code: s.contains(Style::CODE),
                    bold: false,
                    italic: false,
                })?,
                formulas: formulas(self.context, parsed)?,
            };
            let size = parsed.font.size_at(size);
            boxes.push(measuring.bounds(self.context.engine, size, self.style.resolution));
        }
        Ok(boxes)
    }

    /// A line with only images.
    fn height_without_text(&self, measures: &Measures, print_width: i64) -> i64 {
        if line::is_mixed(&self.fonts()) {
            self.style.settings.box_height(measures)
        } else {
            strip(print_width, self.lines.len())
        }
    }

    /// Faces, advances and images of a line; the line width counts the ink of the last part
    /// (FR-MD-05, FR-MD-06).
    fn lay_out(
        &mut self,
        index: usize,
        size: FontSize,
        _text: Option<TextBox>,
        image_height: i64,
    ) -> Result<LaidOut<Vec<SetPart>>, RenderError> {
        let Parsed { sections, font, .. } = &self.lines[index].parsed;
        let size = font.size_at(size);
        let mut parts = Vec::with_capacity(sections.len());
        let mut width = 0;
        let last = sections.len().saturating_sub(1);
        for (position, section) in sections.iter().enumerate() {
            let style = (&**font, size, self.style);
            let set = lay_out_section(self.context, section, style, image_height)?;
            width += if position == last {
                set.ink
            } else {
                set.advance
            };
            parts.push(set);
        }
        let image_height = parts.iter().find_map(|set| match &set.part {
            Part::Image(image) => Some(i64::from(image.height())),
            Part::Text { .. } | Part::Formula { .. } => None,
        });
        Ok(LaidOut {
            content: parts,
            width,
            image_height,
        })
    }

    #[allow(clippy::cast_possible_truncation)]
    fn draw(&mut self, target: &mut Bitmap, parts: &Vec<SetPart>, place: &Place) {
        let (engine, resolution) = (&mut *self.context.engine, self.style.resolution);
        let font = self.lines[place.index].font.at(place.size, resolution);
        let baseline = place.baseline;
        let thick = (place.max_height / LINE_DIVISOR).max(1);
        let (top, bottom) = TextBox::rows(engine.measure(font, X_HEIGHT_REFERENCE));
        let x_height = bottom - top;
        let mut x = i64::from(place.x);
        for (position, set) in parts.iter().enumerate() {
            let is_last = position + 1 == parts.len();
            let width = extent(if is_last { set.ink } else { set.advance });
            let style = match &set.part {
                Part::Image(image) => {
                    target.draw(image, x, baseline - i64::from(image.height()));
                    Style::PLAIN
                }
                Part::Text { text, face, style } => {
                    let origin = (x as i32, baseline as i32);
                    engine.draw(face.at(font.size, resolution), text, target, origin);
                    *style
                }
                Part::Formula { drawn, style } => {
                    for &(dx, dy) in &drawn.dots {
                        target.dot(x + i64::from(dx), baseline + i64::from(dy));
                    }
                    *style
                }
            };
            if style.contains(Style::UNDERLINE) {
                target.fill(x, baseline + thick, width, extent(thick));
            }
            if style.contains(Style::STRIKE) {
                let y = baseline - x_height / 2 - thick / 2;
                target.fill(x, y, width, extent(thick));
            }
            x += i64::from(set.advance);
        }
    }

    /// The horizontal rules (FR-MD-04).
    fn draw_between(
        &mut self,
        bitmap: &mut Bitmap,
        block: &Placed,
        problems: &mut Problems,
    ) -> Result<(), TextError> {
        let settings = block.style.settings;
        // FR-MD-04: the C position only for the layout of FR-TXT-05
        let in_strip = settings.distribution == LineDistribution::Around
            && block.space.explicit.is_none()
            && settings.vbox == VBox::Ink
            && !block.mixed;
        let mut rules = Bitmap::new(bitmap.width(), bitmap.height());
        let mut end_of_strip = 0;
        for (index, line) in self.lines.iter().enumerate() {
            end_of_strip += strip(block.space.print_width, self.lines.len());
            if !line.parsed.rule_after {
                continue;
            }
            // in the middle between the ink (with images) of the two lines (FR-TXT-07)
            let ink_edge = |line: usize, bottom: bool| {
                let ink = block.inks.get(line)?;
                let baseline = block.placement.baselines.get(line)?;
                Some(baseline + if bottom { ink.bottom } else { ink.top })
            };
            let y = match (in_strip, ink_edge(index, true), ink_edge(index + 1, false)) {
                (false, Some(end), Some(start)) => (end + start + 1) / 2,
                _ => end_of_strip,
            };
            rules.fill(0, y - 1, rules.width(), 2);
        }
        // Q-140: where lines may overlap, a rule must not overlap a text line either
        for (line, text) in block.separate.iter().enumerate() {
            if vertical::overlap(text, &rules) {
                problems.report(TextError::RuleOverlaps { line: line + 1 })?;
            }
        }
        bitmap.draw(&rules, 0, 0);
        Ok(())
    }
}

/// The part of the tape for one of `count` lines (FR-TXT-05).
fn strip(print_width: i64, count: usize) -> i64 {
    print_width / i64::try_from(count.max(1)).unwrap_or(i64::MAX)
}

/// Splits the entries into text lines and rules (FR-MD-04) and parses the lines, without
/// `markdown` only formulas (FR-TEX-01); checks image paths (FR-MD-05).
fn parse_entries(
    entries: &[Line],
    markdown: bool,
    latex: bool,
) -> Result<Vec<Parsed>, MarkdownError> {
    let mut lines: Vec<Parsed> = Vec::new();
    for (index, line) in entries.iter().enumerate() {
        let entry = line.text.as_str();
        if markdown && is_rule(entry) {
            match lines.last_mut() {
                Some(before) if !before.rule_after && index + 1 < entries.len() => {
                    before.rule_after = true;
                }
                _ => return Err(MarkdownError::RulePlacement),
            }
            continue;
        }
        let sections = match (markdown, latex) {
            (false, _) => parse_plain(entry),
            (true, false) => parse_line(entry),
            (true, true) => parse_line_with_formulas(entry),
        };
        let sections: Vec<Section> = sections.into_iter().filter_map(with_values).collect();
        for section in &sections {
            if let Section::Image { path } = section {
                local_path(path)?;
            }
        }
        lines.push(Parsed {
            sections,
            rule_after: false,
            font: Rc::clone(&line.font),
        });
    }
    Ok(lines)
}

/// `section` with the values of its literals (FR-EXT-09); `None` if only empty ones remain.
fn with_values(mut section: Section) -> Option<Section> {
    let (Section::Text { text, .. }
    | Section::Image { path: text }
    | Section::Formula { tex: text, .. }) = &mut section;
    let value = plain(text);
    let empty = value.is_empty() && !text.is_empty();
    *text = value;
    (!empty).then_some(section)
}

/// The local path of an image destination: without `file://` and then decoded, before a Windows
/// drive also without the slash (`file:///C:/logo.png`); other URLs are refused (FR-MD-05).
fn local_path(destination: &str) -> Result<String, MarkdownError> {
    let url_path = destination.strip_prefix(FILE_PREFIX);
    let path = url_path.unwrap_or(destination);
    if path.contains("://") {
        return Err(MarkdownError::RemoteImage(path.to_owned()));
    }
    let Some(url_path) = url_path else {
        return Ok(path.to_owned());
    };
    let path = percent_decoded(url_path);
    Ok(match path.strip_prefix('/') {
        Some(drive) if starts_with_drive(drive) => drive.to_owned(),
        _ => path,
    })
}

/// `text` with `%` and two hexadecimal digits as the byte with this value (Q-261). Any other `%`
/// stays, and so does the whole text if the result is not UTF-8.
fn percent_decoded(text: &str) -> String {
    let hex = |digit: u8| {
        char::from(digit)
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
    };
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        let encoded = match tail {
            [high, low, after @ ..] if *first == b'%' => {
                hex(*high).zip(hex(*low)).map(|(h, l)| (h << 4 | l, after))
            }
            _ => None,
        };
        let (byte, after) = encoded.unwrap_or((*first, tail));
        out.push(byte);
        rest = after;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Whether `path` starts with a Windows drive such as `C:/`.
fn starts_with_drive(path: &str) -> bool {
    matches!(path.as_bytes(), [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic())
}

/// The measuring text of a line as runs (FR-TXT-04, FR-MD-06, FR-MD-07): the plain text, in bold
/// if the line contains bold text, followed by the measuring suffix.
fn measuring(
    context: &mut Context<'_>,
    line: &Parsed,
    style: &LabelStyle,
) -> Result<Measuring, RenderError> {
    let bold = line.sections.iter().any(
        |section| matches!(section, Section::Text { style, .. } if style.contains(Style::BOLD)),
    );
    let mut runs = runs(context, line, style, |s| Variant {
        code: s.contains(Style::CODE),
        bold,
        italic: false,
    })?;
    let suffix = Variant {
        code: false,
        bold,
        italic: false,
    };
    runs.push((
        suffix.face(context, &line.font, style)?,
        format!(
            "{MEASURE_SUFFIX}{}",
            style.settings.measuring_extra(&style.measure_extra)
        ),
    ));
    Ok(Measuring {
        runs,
        formulas: formulas(context, line)?,
    })
}

/// The formulas of a line (FR-TEX-03).
fn formulas(context: &mut Context<'_>, line: &Parsed) -> Result<Vec<Rc<Formula>>, RenderError> {
    line.sections
        .iter()
        .filter_map(|section| match section {
            Section::Formula { tex, .. } => Some(context.formula(tex, &line.font)),
            _ => None,
        })
        .collect()
}

/// The text of a line as runs of one face each; images and formulas are left out.
fn runs(
    context: &mut Context<'_>,
    line: &Parsed,
    style: &LabelStyle,
    variant: impl Fn(Style) -> Variant,
) -> Result<Vec<(Face, String)>, RenderError> {
    let mut runs: Vec<(Variant, String)> = Vec::new();
    for section in &line.sections {
        let Section::Text { text, style: s } = section else {
            continue;
        };
        let v = variant(*s);
        match runs.last_mut() {
            Some((last, run)) if *last == v => run.push_str(text),
            _ => runs.push((v, text.clone())),
        }
    }
    runs.into_iter()
        .map(|(v, text)| Ok((v.face(context, &line.font, style)?, text)))
        .collect()
}

/// A section with its advance and the right edge of its ink (FR-MD-05, FR-MD-06).
fn lay_out_section(
    context: &mut Context<'_>,
    section: &Section,
    (font, size, style): (&FontSettings, FontSize, &LabelStyle),
    image_height: i64,
) -> Result<SetPart, RenderError> {
    let resolution = style.resolution;
    let (part, advance, ink) = match section {
        Section::Image { path } => {
            let path = local_path(path)?;
            let height = u32::try_from(image_height).unwrap_or(1);
            let conversion = style.settings.image_conversion();
            let (file, stretch) = (Path::new(&path), resolution.stretch());
            let image = image::load_with_height(context.images, file, height, conversion, stretch)
                .map_err(|_| MarkdownError::Image(path.clone()))?;
            let advance = i32::try_from(image.width()).unwrap_or(i32::MAX);
            (Part::Image(image), advance, advance)
        }
        Section::Formula { tex, style } => {
            let formula = context.formula(tex, font)?;
            let drawn = formula.draw(context.engine, size, resolution);
            let (advance, ink) = (drawn.advance, drawn.bounds().map_or(0, |ink| ink.right));
            let style = *style;
            (Part::Formula { drawn, style }, advance, ink)
        }
        Section::Text { text, style: s } => {
            let face = Variant::of(*s).face(context, font, style)?;
            let font = face.at(size, resolution);
            let advance = context.engine.advance(font, text);
            let ink = context.engine.right_edge(font, text);
            let part = Part::Text {
                text: text.clone(),
                style: *s,
                face,
            };
            (part, advance, ink)
        }
    };
    Ok(SetPart { part, advance, ink })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(lines: &[&str]) -> Vec<Line> {
        let style = LabelStyle::default_for_tests();
        crate::line::lines_of(&lines.iter().map(ToString::to_string).collect(), &style)
    }

    #[test]
    fn fr_md_04_rule_placement() {
        let lines = parse_entries(&entries(&["a", "---", "b", "***", "c"]), true, false).unwrap();
        let rules: Vec<bool> = lines.iter().map(|line| line.rule_after).collect();
        assert_eq!(rules, [true, true, false]);
        for wrong in [
            &["---", "a"][..],
            &["a", "---"],
            &["a", "---", "___", "b"],
            &["---"],
        ] {
            assert_eq!(
                parse_entries(&entries(wrong), true, false).unwrap_err(),
                MarkdownError::RulePlacement,
                "{wrong:?}"
            );
        }
    }

    #[test]
    fn fr_md_05_local_paths() {
        assert_eq!(local_path("logo.png").as_deref(), Ok("logo.png"));
        assert_eq!(local_path("file:///tmp/x.png").as_deref(), Ok("/tmp/x.png"));
        for (url, path) in [
            ("file:///C:/labels/logo.png", "C:/labels/logo.png"),
            ("file:///d:\\logo.png", "d:\\logo.png"),
            // no URL, or no drive
            ("/C:/logo.png", "/C:/logo.png"),
            ("file:///C:logo.png", "/C:logo.png"),
            ("file:///cc:/logo.png", "/cc:/logo.png"),
            // Q-261: %XX only in URLs
            ("file:///tmp/my%20logo.png", "/tmp/my logo.png"),
            ("file:///Gr%C3%B6%c3%9Fe.png", "/Größe.png"),
            ("file:///Größe%20.png", "/Größe .png"),
            ("file:///50%2520x.png", "/50%20x.png"),
            ("file:///C%3A/my%20logo.png", "C:/my logo.png"),
            ("file:///ab%3A%2F%2Fc.png", "/ab://c.png"),
            ("my%20logo.png", "my%20logo.png"),
            // not encoded, or not UTF-8
            ("file:///100%.png", "/100%.png"),
            ("file:///a%", "/a%"),
            ("file:///a%2", "/a%2"),
            ("file:///a%+1%ö0%zz", "/a%+1%ö0%zz"),
            ("file:///%FF%20.png", "/%FF%20.png"),
        ] {
            assert_eq!(local_path(url).as_deref(), Ok(path), "{url}");
        }
        assert_eq!(
            local_path("https://example.com/x.png"),
            Err(MarkdownError::RemoteImage(
                "https://example.com/x.png".into()
            ))
        );
        assert_eq!(
            local_path("file://http://x"),
            Err(MarkdownError::RemoteImage("http://x".into()))
        );
        // checked while parsing, before any font is loaded
        assert_eq!(
            parse_entries(&entries(&["![a](ftp://x/y.png)"]), true, false).unwrap_err(),
            MarkdownError::RemoteImage("ftp://x/y.png".into())
        );
    }

    #[test]
    fn fr_md_06_variant_font_names() {
        let font = FontSettings {
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            symbol_fonts: crate::SymbolFonts::default(),
            size: FontSize::AUTOMATIC,
        };
        let name = |s: Style, name: &str| {
            let font = Variant::of(s).font(&font).unwrap();
            // the variant is the font of this name
            assert_eq!(font, NamedFont::text(name).unwrap());
        };
        name(Style::PLAIN, "Roboto");
        name(Style::BOLD | Style::UNDERLINE, "Roboto:bold");
        name(Style::ITALIC, "Roboto:italic");
        name(Style::BOLD | Style::ITALIC, "Roboto:bold:italic");
        name(Style::CODE | Style::BOLD, "Roboto Mono:bold");
        // Q-222: `auto` is another font for code
        let font = FontSettings {
            font: "auto".into(),
            code_font: "auto".into(),
            ..font
        };
        let name = |s: Style| Variant::of(s).font(&font).unwrap().name;
        assert_eq!(name(Style::BOLD), "Roboto:bold");
        assert_eq!(name(Style::CODE | Style::ITALIC), "Roboto Mono:italic");
    }
}
