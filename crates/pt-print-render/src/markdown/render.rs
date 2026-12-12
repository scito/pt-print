// SPDX-License-Identifier: GPL-3.0-only
//! Rendering of a Markdown text block (FR-MD-04…07): font size, line layout, style variants,
//! code font, underline, strikethrough, rules and images.

use std::path::Path;

use super::{Section, Style, is_rule, parse_line};
use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError};
use crate::font_size::FontSize;
use crate::text::{Align, BASELINE_REFERENCE, Face, MEASURE_SUFFIX, TextError, TextEvent};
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
    fn font(self, style: &LabelStyle) -> String {
        let base = if self.code {
            &style.code_font
        } else {
            &style.font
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
}

/// A laid out line: parts with their advance and the right edge of their ink.
struct Line {
    parts: Vec<(Part, i32, i32)>,
    width: i32,
    rule_after: bool,
}

/// Renders a Markdown text block to an image of height `print_width` (FR-MD-01…07).
///
/// # Errors
/// [`RenderError`] for rules in the wrong place, remote or unreadable images, fonts and font
/// sizes.
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation
)]
pub(crate) fn render_markdown(
    context: &mut Context<'_>,
    entries: &[String],
    style: &LabelStyle,
) -> Result<Bitmap, RenderError> {
    let (lines, rule_after) = parse_entries(entries)?;
    let count = lines.len().max(1);
    let count_i64 = count as i64;
    let print_width = i64::from(style.print_width);
    let size = font_size(context, &lines, style)?;

    let regular = context.face(&style.font)?;
    let (mut max_height, ofs) = line_heights(context, &lines, &regular, size, style)?;
    if max_height == 0 {
        // only images
        max_height = print_width / count_i64;
    }
    if max_height * count_i64 > print_width {
        return Err(TextError::TooLarge { size, lines: count }.into());
    }

    let mut laid = Vec::with_capacity(count);
    for ((sections, rule_after), ofs) in lines.into_iter().zip(rule_after).zip(&ofs) {
        // images reach from the top of the line to the baseline (FR-MD-05, Q-61)
        let image_height = (max_height - ofs).clamp(1, max_height);
        laid.push(lay_out(
            context,
            sections,
            rule_after,
            size,
            image_height,
            style,
        )?);
    }
    let length = laid.iter().map(|line| line.width).max().unwrap_or(0).max(0);

    let mut bitmap = Bitmap::new(length as u32, style.print_width);
    let thick = (max_height / LINE_DIVISOR).max(1);
    let x_height = i64::from(
        context
            .engine
            .measure(&regular, X_HEIGHT_REFERENCE, size, style.resolution)
            .height(),
    );
    let unused = print_width - max_height * count_i64;
    let pitch = print_width / count_i64;
    for (index, (line, ofs)) in laid.iter().zip(ofs).enumerate() {
        let baseline = index as i64 * pitch + max_height - ofs + (unused / count_i64) / 2;
        let mut x = i64::from(match style.align {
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
                    copy(&mut bitmap, image, x, baseline - i64::from(image.height()));
                }
                Part::Text {
                    text,
                    style: s,
                    face,
                } => {
                    context.engine.draw(
                        face,
                        &mut bitmap,
                        x as i32,
                        baseline as i32,
                        text,
                        size,
                        style.resolution,
                    );
                    if s.contains(Style::UNDERLINE) {
                        fill(&mut bitmap, x, baseline + thick, width, thick);
                    }
                    if s.contains(Style::STRIKE) {
                        fill(
                            &mut bitmap,
                            x,
                            baseline - x_height / 2 - thick / 2,
                            width,
                            thick,
                        );
                    }
                }
            }
            x += i64::from(*advance);
        }
        if line.rule_after {
            let y = (index as i64 + 1) * pitch;
            fill(&mut bitmap, 0, y - 1, i64::from(length), 2);
        }
    }
    Ok(bitmap)
}

/// `max_height` and the descender offsets `ofs` of the lines, measured on the plain text in the
/// regular variants (FR-MD-06, FR-TXT-05).
fn line_heights(
    context: &mut Context<'_>,
    lines: &[Vec<Section>],
    regular: &Face,
    size: FontSize,
    style: &LabelStyle,
) -> Result<(i64, Vec<i64>), RenderError> {
    let z_bottom = context
        .engine
        .measure(regular, BASELINE_REFERENCE, size, style.resolution)
        .bottom;
    let mut max_height = 0i64;
    let mut ofs = Vec::with_capacity(lines.len());
    for sections in lines {
        let runs = runs(context, sections, style, |s| Variant {
            code: s.contains(Style::CODE),
            bold: false,
            italic: false,
        })?;
        let bounds = context.engine.measure_runs(&runs, size, style.resolution);
        max_height = max_height.max(i64::from(bounds.height()));
        ofs.push(i64::from(bounds.bottom - z_bottom));
    }
    Ok((max_height, ofs))
}

/// Splits the entries into text lines and rules (FR-MD-04) and parses the lines; checks image
/// paths (FR-MD-05).
fn parse_entries(entries: &[String]) -> Result<(Vec<Vec<Section>>, Vec<bool>), MarkdownError> {
    let mut lines: Vec<Vec<Section>> = Vec::new();
    let mut rule_after: Vec<bool> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if is_rule(entry) {
            match rule_after.last_mut() {
                Some(after) if !*after && index + 1 < entries.len() => *after = true,
                _ => return Err(MarkdownError::RulePlacement),
            }
            continue;
        }
        let sections = parse_line(entry);
        for section in &sections {
            if let Section::Image { path } = section {
                local_path(path)?;
            }
        }
        lines.push(sections);
        rule_after.push(false);
    }
    Ok((lines, rule_after))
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

/// Fixed (`--font-size`) or automatic font size (FR-TXT-04, FR-MD-06, FR-MD-07).
fn font_size(
    context: &mut Context<'_>,
    lines: &[Vec<Section>],
    style: &LabelStyle,
) -> Result<FontSize, RenderError> {
    if !style.font_size.is_automatic() {
        context
            .events
            .push(RenderEvent::Text(TextEvent::SettingFontSize(
                style.font_size,
            )));
        if style.font_margin > 0 {
            context
                .events
                .push(RenderEvent::Text(TextEvent::IgnoringFontMargin(
                    style.font_margin,
                )));
        }
        return Ok(style.font_size);
    }
    let count = i64::try_from(lines.len().max(1)).unwrap_or(i64::MAX);
    let want = (i64::from(style.print_width) - 2 * style.font_margin) / count;
    let mut size: Option<FontSize> = None;
    for sections in lines {
        // a line with bold text is measured in bold (FR-MD-06)
        let bold = sections.iter().any(
            |section| matches!(section, Section::Text { style, .. } if style.contains(Style::BOLD)),
        );
        let mut runs = runs(context, sections, style, |s| Variant {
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
            .font(style),
        )?;
        runs.push((suffix_face, MEASURE_SUFFIX.to_owned()));
        let found = context
            .engine
            .find_size(want, |engine, size| {
                engine.measure_runs(&runs, size, style.resolution).height()
            })
            .ok_or_else(|| TextError::not_found(lines.len(), style.print_width))?;
        size = Some(size.map_or(found, |s| s.min(found)));
    }
    let size = size.ok_or_else(|| TextError::not_found(lines.len(), style.print_width))?;
    context
        .events
        .push(RenderEvent::Text(TextEvent::ChoosingFontSize(size)));
    Ok(size)
}

/// The text of a line as runs of one face each; images are left out.
fn runs(
    context: &mut Context<'_>,
    sections: &[Section],
    style: &LabelStyle,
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
        .map(|(v, text)| Ok((context.face(&v.font(style))?, text)))
        .collect()
}

/// Faces, advances and images of a line; the line width counts the ink of the last part
/// (FR-MD-05, FR-MD-06).
fn lay_out(
    context: &mut Context<'_>,
    sections: Vec<Section>,
    rule_after: bool,
    size: FontSize,
    image_height: i64,
    style: &LabelStyle,
) -> Result<Line, RenderError> {
    let mut parts = Vec::with_capacity(sections.len());
    let mut width = 0;
    let last = sections.len().saturating_sub(1);
    for (index, section) in sections.into_iter().enumerate() {
        let (part, advance, ink) = match section {
            Section::Image { path } => {
                let path = local_path(&path)?;
                let height = u32::try_from(image_height).unwrap_or(1);
                let image = image::load_with_height(context.images, Path::new(path), height)
                    .map_err(|_| MarkdownError::Image(path.to_owned()))?
                    .stretch_along(style.resolution.stretch());
                let advance = i32::try_from(image.width()).unwrap_or(i32::MAX);
                (Part::Image(image), advance, advance)
            }
            Section::Text { text, style: s } => {
                let face = context.face(&Variant::of(s).font(style))?;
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
    Ok(Line {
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

    fn entries(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn fr_md_04_rule_placement() {
        let (lines, rules) = parse_entries(&entries(&["a", "---", "b", "***", "c"])).unwrap();
        assert_eq!(lines.len(), 3);
        assert_eq!(rules, [true, true, false]);
        for wrong in [
            &["---", "a"][..],
            &["a", "---"],
            &["a", "---", "___", "b"],
            &["---"],
        ] {
            assert_eq!(
                parse_entries(&entries(wrong)).unwrap_err(),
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
            parse_entries(&entries(&["![a](ftp://x/y.png)"])).unwrap_err(),
            MarkdownError::RemoteImage("ftp://x/y.png".into())
        );
    }

    #[test]
    fn fr_md_06_variant_font_names() {
        let style = LabelStyle {
            print_width: 76,
            resolution: crate::Resolution::square(180),
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            markdown: true,
            font_size: FontSize::AUTOMATIC,
            font_margin: 0,
            text_threshold: None,
            align: Align::Left,
            middlemark: false,
            mirror: false,
            qr_ecc: crate::QrEcc::M,
        };
        let name = |s: Style| Variant::of(s).font(&style);
        assert_eq!(name(Style::PLAIN), "Roboto");
        assert_eq!(name(Style::BOLD | Style::UNDERLINE), "Roboto:bold");
        assert_eq!(name(Style::ITALIC), "Roboto:italic");
        assert_eq!(name(Style::BOLD | Style::ITALIC), "Roboto:bold:italic");
        assert_eq!(name(Style::CODE | Style::BOLD), "Roboto Mono:bold");
    }
}
