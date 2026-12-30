// SPDX-License-Identifier: GPL-3.0-only
//! Rendering of a Markdown text block (FR-MD-04…07): font size, line layout, style variants,
//! code font, underline, strikethrough, rules and images.

use std::path::Path;
use std::rc::Rc;

use super::{Section, Style, is_rule, parse_line, parse_line_with_formulas};
use crate::bidi::{self, Direction};
use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError};
use crate::font;
use crate::font_size::FontSize;
use crate::line::{self, Line, LineFont};
use crate::literal::plain;
use crate::math::{Drawn, Formula, parse_plain};
use crate::resolution::Resolution;
use crate::text::{Align, Face, MEASURE_SUFFIX, TextEngine, TextError, TextEvent, smaller};
use crate::vertical::{self, Frame, LineDistribution, LineInk, Measures, Problems, VBox};
use crate::{RenderEvent, image};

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

    /// `<font>`, `<font>:bold`, `<font>:italic`, `<font>:bold:italic` (FR-MD-06, FR-MD-07).
    fn font(self, font: &LineFont) -> String {
        let base = if self.code {
            font::code_font(&font.code_font)
        } else {
            font.font.clone()
        };
        let bold = if self.bold { ":bold" } else { "" };
        let italic = if self.italic { ":italic" } else { "" };
        format!("{base}{bold}{italic}")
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
    /// Top and bottom of the ink relative to the baseline.
    fn edges(&self, engine: &mut TextEngine, size: FontSize, resolution: Resolution) -> (i64, i64) {
        let text = engine.measure_runs(&self.runs, size, resolution);
        let bounds = self.formulas.iter().fold(text, |bounds, formula| {
            bounds.union(formula.draw(engine, size, resolution).bounds())
        });
        (i64::from(bounds.top), i64::from(bounds.bottom))
    }
}

/// The parsed lines of a block with what measures them; one entry per line each.
struct Block {
    lines: Vec<Vec<Section>>,
    rule_after: Vec<bool>,
    fonts: Vec<Rc<LineFont>>,
    measuring: Vec<Measuring>,
    /// The regular face of the font of each line.
    regular: Vec<Face>,
}

impl Block {
    /// The measures of the lines at the automatic size `size`: those of their regular face and
    /// of the measuring texts of all lines with the same font and size (FR-TXT-07, Q-214).
    fn measures(
        &self,
        engine: &mut TextEngine,
        size: FontSize,
        resolution: Resolution,
    ) -> Vec<Measures> {
        line::by_font(&self.fonts, |same| {
            let first = same[0];
            let size = self.fonts[first].size_at(size);
            let boxes: Vec<(i64, i64)> = same
                .iter()
                .map(|&index| self.measuring[index].edges(engine, size, resolution))
                .collect();
            engine
                .font_measures(&self.regular[first], size, resolution)
                .with_measuring_texts(boxes)
        })
    }
}

/// A laid out line: parts with their advance and the right edge of their ink.
struct LaidOut {
    parts: Vec<(Part, i32, i32)>,
    width: i32,
    rule_after: bool,
}

impl LaidOut {
    /// Height of the images of the line (they all have the same height), if it has any.
    fn image_height(&self) -> Option<i64> {
        self.parts.iter().find_map(|(part, _, _)| match part {
            Part::Image(image) => Some(i64::from(image.height())),
            Part::Text { .. } | Part::Formula { .. } => None,
        })
    }
}

/// Renders a text block made of sections, i.e. Markdown (FR-MD-01…07) or text with formulas
/// (FR-TEX-03), to an image of height `print_width` (FR-TXT-07); with `compact` as high as the block (as [`crate::text::TextStyle::compact`], FR-LAY-06).
///
/// # Errors
/// [`RenderError`] for rules in the wrong place, remote or unreadable images, fonts, font
/// sizes and overlapping lines.
pub(crate) fn render_sections(
    context: &mut Context<'_>,
    entries: &[Line],
    style: &LabelStyle,
    compact: bool,
) -> Result<Bitmap, RenderError> {
    let (lines, rule_after, fonts) = parse_entries(entries, style.markdown, style.latex)?;
    check_direction(&lines, style)?;
    let mut regular = Vec::with_capacity(fonts.len());
    for font in &fonts {
        regular.push(context.face(&font.font, &font.symbol_fonts, style.vertical.ligatures)?);
    }
    let block = Block {
        measuring: measuring_runs(context, &lines, &fonts, style)?,
        lines,
        rule_after,
        fonts,
        regular,
    };
    let automatic = line::is_automatic(&block.fonts);
    let shrinks = automatic && (style.vertical.shrinks() || line::is_mixed(&block.fonts));
    let mut size = font_size(context, &block, style, !shrinks)?;
    let mut problems = Problems::new(style.force);
    loop {
        let mut attempt = if automatic {
            Problems::strict()
        } else {
            // a fixed size is not searched: `-f` applies at once (FR-CLI-14)
            Problems::new(style.force)
        };
        match render_at(context, &block, size, (style, compact), &mut attempt) {
            Ok(bitmap) => {
                if shrinks {
                    announce(context, &block, size);
                }
                forced(context, attempt);
                return Ok(bitmap);
            }
            // `font`, `cap`, lines of different sizes: smaller until the ink fits (Q-128, Q-139,
            // Q-214)
            Err(RenderError::Text(error)) if shrinks && style.vertical.shrinkable(&error) => {
                match smaller(size, style.vertical.min_size()) {
                    Some(next) => size = next,
                    // `-f`: at 4 pt with warnings (FR-CLI-14)
                    None if style.force => break,
                    None => {
                        let count = block.lines.len();
                        return Err(TextError::not_found(count, style.print_width).into());
                    }
                }
            }
            Err(RenderError::Text(error)) if style.force && vertical::forceable(&error) => break,
            Err(error) => return Err(error),
        }
    }
    if shrinks {
        announce(context, &block, size);
    }
    let bitmap = render_at(context, &block, size, (style, compact), &mut problems)?;
    forced(context, problems);
    Ok(bitmap)
}

/// Text from right to left is an error: the sections of a line are set from left to right
/// (FR-EXT-18, Q-237 (7)).
fn check_direction(lines: &[Vec<Section>], style: &LabelStyle) -> Result<(), TextError> {
    let option = if style.markdown { "markdown" } else { "latex" };
    if style.vertical.direction == Direction::Rtl {
        return Err(TextError::DirectionRtl { option });
    }
    let found = lines.iter().flatten().find_map(|section| match section {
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

/// Reports the font sizes of the lines (FR-TXT-04).
fn announce(context: &mut Context<'_>, block: &Block, size: FontSize) {
    let events = line::size_events(&block.fonts, size);
    context
        .events
        .extend(events.into_iter().map(RenderEvent::Text));
}

/// The problems that `-f` turned into warnings (FR-CLI-14).
fn forced(context: &mut Context<'_>, problems: Problems) {
    context.events.extend(
        problems
            .into_found()
            .into_iter()
            .map(|error| RenderEvent::Text(TextEvent::Forced(error))),
    );
}

/// Lays out and draws the lines at the automatic size `size` (FR-MD-04…07, FR-TXT-07).
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::too_many_lines
)]
fn render_at(
    context: &mut Context<'_>,
    block: &Block,
    size: FontSize,
    (style, compact): (&LabelStyle, bool),
    problems: &mut Problems,
) -> Result<Bitmap, RenderError> {
    let count = block.lines.len().max(1);
    let count_i64 = count as i64;
    let across = style.resolution.across;
    let measures = block.measures(context.engine, size, style.resolution);
    let mixed = line::is_mixed(&block.fonts);
    let height_px = if compact {
        let height = style.vertical.block_height(&measures, across).max(1);
        u32::try_from(height).unwrap_or(u32::MAX)
    } else {
        style.print_width
    };
    let print_width = i64::from(height_px);
    let has_edges = style.vertical.vbox != VBox::Ink;

    let text_boxes = line_boxes(context, block, size, style)?;
    // `max_height` of the lines with the same font and size
    let heights = line::by_font(&block.fonts, |same| {
        let heights = same.iter().map(|&at| text_boxes[at].1 - text_boxes[at].0);
        match heights.max().unwrap_or(0) {
            // only images
            0 if mixed => style.vertical.box_height(&measures[same[0]]),
            0 => print_width / count_i64,
            height => height,
        }
    });
    let text_inks: Vec<LineInk> = text_boxes
        .iter()
        .zip(measures.iter().zip(&heights))
        .map(
            |(&(top, bottom), (measures, max_height))| match style.vertical.box_edges(measures) {
                None => LineInk::ink(top, bottom, bottom - measures.z_bottom, *max_height),
                Some((box_top, _)) => LineInk {
                    top,
                    bottom,
                    box_top,
                },
            },
        )
        .collect();
    let too_large = || TextError::TooLarge {
        size: line::largest(&block.fonts, size),
        lines: count,
    };
    let frame = Frame::new(&style.vertical, print_width, &measures, &heights, across);
    if style.vertical.distribution != LineDistribution::Stack {
        // the boxes do not depend on the images: fail before loading them; with `-f` the
        // problems are reported by the placement below
        vertical::place_with(
            &style.vertical,
            &text_inks,
            &frame,
            too_large(),
            &mut Problems::new(problems.force()),
        )?;
    }

    let mut laid = Vec::with_capacity(count);
    for (index, (ink, line_box)) in text_inks.iter().zip(&frame.boxes).enumerate() {
        // images reach from the top of the line box to the baseline (FR-MD-05, Q-61): with
        // `ink` `max_height − ofs`
        let image_height = (-ink.box_top).clamp(1, line_box.height.max(1));
        laid.push(lay_out(
            context,
            block.lines[index].clone(),
            block.rule_after[index],
            (&block.fonts[index], size),
            image_height,
            style,
        )?);
    }
    // with `stack` the ink of a line includes its images (FR-TXT-07)
    let inks: Vec<LineInk> = laid
        .iter()
        .zip(&text_inks)
        .map(|(line, ink)| match line.image_height() {
            Some(height) => LineInk {
                top: ink.top.min(-height),
                bottom: ink.bottom.max(0),
                ..*ink
            },
            None => *ink,
        })
        .collect();
    let placement = vertical::place_with(&style.vertical, &inks, &frame, too_large(), problems)?;
    if has_edges && !vertical::ink_fits(&placement, &inks, print_width) {
        problems.report(too_large())?;
    }
    let length = laid.iter().map(|line| line.width).max().unwrap_or(0).max(0);

    let mut bitmap = Bitmap::new(length as u32, height_px);
    let pitch = print_width / count_i64;
    // FR-MD-04: the C position only for the layout of FR-TXT-05
    let rule_in_strip = style.vertical.distribution == LineDistribution::Around
        && frame.explicit.is_none()
        && !has_edges
        && !mixed;
    let overlap = style.vertical.may_overlap(&measures, across);
    let mut separate = Vec::new();
    for (index, (line, &baseline)) in laid.iter().zip(&placement.baselines).enumerate() {
        let size = block.fonts[index].size_at(size);
        let thick = (heights[index] / LINE_DIVISOR).max(1);
        let x_height = i64::from(
            context
                .engine
                .measure(
                    &block.regular[index],
                    X_HEIGHT_REFERENCE,
                    size,
                    style.resolution,
                )
                .height(),
        );
        let target = if overlap {
            separate.push(Bitmap::new(length as u32, height_px));
            separate.last_mut().unwrap_or(&mut bitmap)
        } else {
            &mut bitmap
        };
        let mut x = i64::from(match style.align() {
            Align::Left => 0,
            Align::Center => (length - line.width) / 2,
            Align::Right => length - line.width,
        });
        for (position, (part, advance, ink)) in line.parts.iter().enumerate() {
            let width = i64::from(if position + 1 == line.parts.len() {
                *ink
            } else {
                *advance
            });
            match part {
                Part::Image(image) => {
                    copy(target, image, x, baseline - i64::from(image.height()));
                }
                Part::Text { text, face, .. } => {
                    context.engine.draw(
                        face,
                        target,
                        x as i32,
                        baseline as i32,
                        text,
                        size,
                        style.resolution,
                    );
                }
                Part::Formula { drawn, .. } => {
                    for &(dx, dy) in &drawn.dots {
                        dot(target, x + i64::from(dx), baseline + i64::from(dy));
                    }
                }
            }
            if let Part::Text { style: s, .. } | Part::Formula { style: s, .. } = part {
                if s.contains(Style::UNDERLINE) {
                    fill(target, x, baseline + thick, width, thick);
                }
                if s.contains(Style::STRIKE) {
                    fill(target, x, baseline - x_height / 2 - thick / 2, width, thick);
                }
            }
            x += i64::from(*advance);
        }
    }
    vertical::join_lines_with(&mut bitmap, &separate, problems)?;
    let mut rules = Bitmap::new(length as u32, height_px);
    for (index, line) in laid.iter().enumerate() {
        if !line.rule_after {
            continue;
        }
        // in the middle between the ink (with images) of the two lines (FR-TXT-07)
        let ink_edge = |line: usize, bottom: bool| {
            let ink = inks.get(line)?;
            let baseline = placement.baselines.get(line)?;
            Some(baseline + if bottom { ink.bottom } else { ink.top })
        };
        let y = match (
            rule_in_strip,
            ink_edge(index, true),
            ink_edge(index + 1, false),
        ) {
            (false, Some(end), Some(start)) => (end + start + 1) / 2,
            _ => (index as i64 + 1) * pitch,
        };
        fill(&mut rules, 0, y - 1, i64::from(length), 2);
    }
    // Q-140: where lines may overlap, a rule must not overlap a text line either
    for (line, text) in separate.iter().enumerate() {
        if vertical::overlap(text, &rules) {
            problems.report(TextError::RuleOverlaps { line: line + 1 })?;
        }
    }
    vertical::join_lines(&mut bitmap, &[rules])?;
    Ok(bitmap)
}

/// The ink of the lines (top and bottom), measured on the plain text in the regular variants
/// (FR-MD-06, FR-TXT-05).
fn line_boxes(
    context: &mut Context<'_>,
    block: &Block,
    size: FontSize,
    style: &LabelStyle,
) -> Result<Vec<(i64, i64)>, RenderError> {
    let mut boxes = Vec::with_capacity(block.lines.len());
    for (sections, font) in block.lines.iter().zip(&block.fonts) {
        let measuring = Measuring {
            runs: runs(context, sections, (font, style), |s| Variant {
                code: s.contains(Style::CODE),
                bold: false,
                italic: false,
            })?,
            formulas: formulas(context, sections, font)?,
        };
        boxes.push(measuring.edges(context.engine, font.size_at(size), style.resolution));
    }
    Ok(boxes)
}

/// Splits the entries into text lines and rules (FR-MD-04) and parses the lines, without
/// `markdown` only formulas (FR-TEX-01); checks image paths (FR-MD-05).
#[allow(clippy::type_complexity)]
fn parse_entries(
    entries: &[Line],
    markdown: bool,
    latex: bool,
) -> Result<(Vec<Vec<Section>>, Vec<bool>, Vec<Rc<LineFont>>), MarkdownError> {
    let mut lines: Vec<Vec<Section>> = Vec::new();
    let mut rule_after: Vec<bool> = Vec::new();
    let mut fonts = Vec::new();
    for (index, line) in entries.iter().enumerate() {
        let entry = line.text.as_str();
        if markdown && is_rule(entry) {
            match rule_after.last_mut() {
                Some(after) if !*after && index + 1 < entries.len() => *after = true,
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
        lines.push(sections);
        rule_after.push(false);
        fonts.push(Rc::clone(&line.font));
    }
    Ok((lines, rule_after, fonts))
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

/// The local path of an image destination: without `file://`; other URLs are refused
/// (FR-MD-05).
fn local_path(path: &str) -> Result<&str, MarkdownError> {
    let path = path.strip_prefix(FILE_PREFIX).unwrap_or(path);
    if path.contains("://") {
        return Err(MarkdownError::RemoteImage(path.to_owned()));
    }
    Ok(path)
}

/// The measuring text of every line as runs (FR-TXT-04, FR-MD-06, FR-MD-07): the plain text,
/// in bold if the line contains bold text, followed by the measuring suffix.
fn measuring_runs(
    context: &mut Context<'_>,
    lines: &[Vec<Section>],
    fonts: &[Rc<LineFont>],
    style: &LabelStyle,
) -> Result<Vec<Measuring>, RenderError> {
    lines
        .iter()
        .zip(fonts)
        .map(|(sections, font)| {
            let bold = sections.iter().any(|section| {
                matches!(section, Section::Text { style, .. } if style.contains(Style::BOLD))
            });
            let mut runs = runs(context, sections, (font, style), |s| Variant {
                code: s.contains(Style::CODE),
                bold,
                italic: false,
            })?;
            let suffix_face = context.face(
                &Variant {
                    code: false,
                    bold,
                    italic: false,
                }
                .font(font),
                &font.symbol_fonts,
                style.vertical.ligatures,
            )?;
            runs.push((
                suffix_face,
                format!(
                    "{MEASURE_SUFFIX}{}",
                    style.vertical.measuring_extra(&style.measure_extra)
                ),
            ));
            Ok(Measuring {
                runs,
                formulas: formulas(context, sections, font)?,
            })
        })
        .collect()
}

/// Fixed (`--font-size`) or automatic font size (FR-TXT-04, FR-TXT-07, FR-MD-06, FR-MD-07);
/// `announce_now`: report the automatic size now (not with `font`/`cap`, which may reduce it).
fn font_size(
    context: &mut Context<'_>,
    block: &Block,
    style: &LabelStyle,
    announce_now: bool,
) -> Result<FontSize, RenderError> {
    if !line::is_automatic(&block.fonts) {
        let size = line::largest(&block.fonts, FontSize::AUTOMATIC);
        announce(context, block, size);
        return Ok(size);
    }
    let not_found = || TextError::not_found(block.lines.len(), style.print_width);
    if block.lines.is_empty() {
        return Err(not_found().into());
    }
    let want = i64::from(style.print_width);
    let across = style.resolution.across;
    let size = context
        .engine
        .find_size(
            want,
            style.vertical.min_size(),
            style.vertical.max_font_size,
            |engine, size| {
                let measures = block.measures(engine, size, style.resolution);
                style.vertical.block_height(&measures, across)
            },
        )
        .ok_or_else(not_found)?;
    if announce_now {
        announce(context, block, size);
    }
    Ok(size)
}

/// The formulas of a line (FR-TEX-03).
fn formulas(
    context: &mut Context<'_>,
    sections: &[Section],
    font: &LineFont,
) -> Result<Vec<Rc<Formula>>, RenderError> {
    sections
        .iter()
        .filter_map(|section| match section {
            Section::Formula { tex, .. } => {
                Some(context.formula(tex, &font.font, &font.symbol_fonts))
            }
            _ => None,
        })
        .collect()
}

/// The text of a line as runs of one face each; images and formulas are left out.
fn runs(
    context: &mut Context<'_>,
    sections: &[Section],
    (font, style): (&LineFont, &LabelStyle),
    variant: impl Fn(Style) -> Variant,
) -> Result<Vec<(Face, String)>, RenderError> {
    let mut runs: Vec<(Variant, String)> = Vec::new();
    for section in sections {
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
        .map(|(v, text)| {
            Ok((
                context.face(&v.font(font), &font.symbol_fonts, style.vertical.ligatures)?,
                text,
            ))
        })
        .collect()
}

/// Faces, advances and images of a line; the line width counts the ink of the last part
/// (FR-MD-05, FR-MD-06).
fn lay_out(
    context: &mut Context<'_>,
    sections: Vec<Section>,
    rule_after: bool,
    (font, size): (&LineFont, FontSize),
    image_height: i64,
    style: &LabelStyle,
) -> Result<LaidOut, RenderError> {
    let size = font.size_at(size);
    let mut parts = Vec::with_capacity(sections.len());
    let mut width = 0;
    let last = sections.len().saturating_sub(1);
    for (index, section) in sections.into_iter().enumerate() {
        let (part, advance, ink) = match section {
            Section::Image { path } => {
                let path = local_path(&path)?;
                let height = u32::try_from(image_height).unwrap_or(1);
                let conversion = style.vertical.image_conversion();
                let stretch = style.resolution.stretch();
                let file = Path::new(path);
                let image =
                    image::load_with_height(context.images, file, height, conversion, stretch)
                        .map_err(|_| MarkdownError::Image(path.to_owned()))?;
                let advance = i32::try_from(image.width()).unwrap_or(i32::MAX);
                (Part::Image(image), advance, advance)
            }
            Section::Formula { tex, style: s } => {
                let drawn = context.formula(&tex, &font.font, &font.symbol_fonts)?.draw(
                    context.engine,
                    size,
                    style.resolution,
                );
                let (advance, ink) = (drawn.advance, drawn.bounds().right);
                (Part::Formula { drawn, style: s }, advance, ink)
            }
            Section::Text { text, style: s } => {
                let face = context.face(
                    &Variant::of(s).font(font),
                    &font.symbol_fonts,
                    style.vertical.ligatures,
                )?;
                let advance = context.engine.advance(&face, &text, size, style.resolution);
                let ink = context
                    .engine
                    .measure(&face, &text, size, style.resolution)
                    .right;
                (
                    Part::Text {
                        text,
                        style: s,
                        face,
                    },
                    advance,
                    ink,
                )
            }
        };
        width += if index == last { ink } else { advance };
        parts.push((part, advance, ink));
    }
    Ok(LaidOut {
        parts,
        width,
        rule_after,
    })
}

/// Fills `width` x `height` pixels from (`x`, `y`); pixels outside are ignored.
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn fill(bitmap: &mut Bitmap, x: i64, y: i64, width: i64, height: i64) {
    for py in y.max(0)..y + height {
        for px in x.max(0)..x + width {
            bitmap.set(px as u32, py as u32, true);
        }
    }
}

/// Sets the dot (`x`, `y`) black; a dot outside is ignored.
fn dot(bitmap: &mut Bitmap, x: i64, y: i64) {
    if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
        bitmap.set(x, y, true);
    }
}

/// Copies the black pixels of `image` with its top left corner at (`x`, `y`).
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn copy(bitmap: &mut Bitmap, image: &Bitmap, x: i64, y: i64) {
    for iy in 0..image.height() {
        for ix in 0..image.width() {
            let (px, py) = (x + i64::from(ix), y + i64::from(iy));
            if image.get(ix, iy) && px >= 0 && py >= 0 {
                bitmap.set(px as u32, py as u32, true);
            }
        }
    }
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
        let (lines, rules, _) =
            parse_entries(&entries(&["a", "---", "b", "***", "c"]), true, false).unwrap();
        assert_eq!(lines.len(), 3);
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
        assert_eq!(local_path("logo.png"), Ok("logo.png"));
        assert_eq!(local_path("file:///tmp/x.png"), Ok("/tmp/x.png"));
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
        let font = LineFont {
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            symbol_fonts: crate::SymbolFonts::default(),
            size: FontSize::AUTOMATIC,
        };
        let name = |s: Style| Variant::of(s).font(&font);
        assert_eq!(name(Style::PLAIN), "Roboto");
        assert_eq!(name(Style::BOLD | Style::UNDERLINE), "Roboto:bold");
        assert_eq!(name(Style::ITALIC), "Roboto:italic");
        assert_eq!(name(Style::BOLD | Style::ITALIC), "Roboto:bold:italic");
        assert_eq!(name(Style::CODE | Style::BOLD), "Roboto Mono:bold");
        // Q-222: `auto` is another font for code
        let font = LineFont {
            font: "auto".into(),
            code_font: "auto".into(),
            ..font
        };
        let name = |s: Style| font::display_name(&Variant::of(s).font(&font));
        assert_eq!(name(Style::BOLD), "Roboto:bold");
        assert_eq!(name(Style::CODE | Style::ITALIC), "Roboto Mono:italic");
    }
}
