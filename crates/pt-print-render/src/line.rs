// SPDX-License-Identifier: GPL-3.0-only
//! The lines of a text block with their fonts and sizes (FR-TXT-07, Q-214). Lines with the same
//! font and size share their measures, so a block in one font and size is laid out as a whole.

use std::rc::Rc;

use crate::bidi::Direction;
use crate::compose::{LabelStyle, RenderEvent};
use crate::escape::special_part;
use crate::font_size::FontSize;
use crate::job::TextBlock;
use crate::literal::plain;
use crate::markdown::image_length;
use crate::resolution::Resolution;
use crate::settings::FontSettings;
use crate::text::{Face, SizedFace, TextEvent};

/// A line of a text block.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub text: String,
    pub font: Rc<FontSettings>,
    /// `--direction`; fixed for the parts of a wrapped line (FR-EXT-18).
    pub direction: Direction,
}

/// The font of a line with its regular face.
pub(crate) struct LineFont {
    pub settings: Rc<FontSettings>,
    pub face: Face,
}

impl LineFont {
    /// The face at the size of the line, `automatic` without `--font-size`.
    pub(crate) fn at(&self, automatic: FontSize, resolution: Resolution) -> SizedFace<'_> {
        self.face.at(self.settings.size_at(automatic), resolution)
    }
}

/// The lines of `block`, tabs as spaces (FR-TXT-01, Q-263); `style` has the font before the first
/// setting inside of it.
pub(crate) fn lines_of(block: &TextBlock, style: &LabelStyle) -> Vec<Line> {
    let mut font = Rc::new(style.settings.fonts.clone());
    let mut settings = block.fonts.iter().peekable();
    let mut lines = Vec::with_capacity(block.lines.len());
    for (index, text) in block.lines.iter().enumerate() {
        while let Some((_, setting)) = settings.next_if(|(from, _)| *from <= index) {
            Rc::make_mut(&mut font).apply(setting.clone());
        }
        lines.push(Line {
            text: tabs_as_spaces(text, style.markdown, style.latex),
            font: Rc::clone(&font),
            direction: style.settings.direction,
        });
    }
    lines
}

/// `text` with a space for each tab; with `markdown` the images stay, as a tab in the path belongs
/// to the name of the file (FR-MD-05).
fn tabs_as_spaces(text: &str, markdown: bool, latex: bool) -> String {
    if !markdown || !text.contains('\t') {
        return text.replace('\t', " ");
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // an image in a code span or a formula is text
        let special = special_part(rest, markdown, latex).map(|(_, length)| length);
        let image = image_length(rest).filter(|_| special.is_none());
        let (part, after) = rest.split_at(special.or(image).unwrap_or(c.len_utf8()));
        if image.is_some() {
            out.push_str(part);
        } else {
            out.push_str(&part.replace('\t', " "));
        }
        rest = after;
    }
    out
}

/// The first line as given, for messages.
pub(crate) fn first_text(lines: &[Line]) -> String {
    lines
        .first()
        .map_or_else(String::new, |line| plain(&line.text))
}

/// The fonts of `lines`.
pub(crate) fn fonts(lines: &[Line]) -> Vec<Rc<FontSettings>> {
    lines.iter().map(|line| Rc::clone(&line.font)).collect()
}

/// Whether a line has the automatic size.
pub(crate) fn is_automatic(fonts: &[Rc<FontSettings>]) -> bool {
    fonts.is_empty() || fonts.iter().any(|font| font.size.is_automatic())
}

/// Whether the lines have different fonts or sizes.
pub(crate) fn is_mixed(fonts: &[Rc<FontSettings>]) -> bool {
    fonts.windows(2).any(|pair| pair[0] != pair[1])
}

/// The largest size of the lines, for messages.
pub(crate) fn largest(fonts: &[Rc<FontSettings>], automatic: FontSize) -> FontSize {
    let sizes = fonts.iter().map(|font| font.size_at(automatic));
    sizes
        .max_by_key(|size| size.as_centi_points())
        .unwrap_or(automatic)
}

/// One value per line, which lines with the same font and size share: `value` gets their indices.
pub(crate) fn by_font<T: Clone>(
    fonts: &[Rc<FontSettings>],
    mut value: impl FnMut(&[usize]) -> T,
) -> Vec<T> {
    let mut values: Vec<T> = Vec::with_capacity(fonts.len());
    for (index, font) in fonts.iter().enumerate() {
        let earlier = fonts.iter().take(index).position(|other| other == font);
        let next = if let Some(first) = earlier {
            values[first].clone()
        } else {
            let same = (index..fonts.len()).filter(|&at| fonts[at] == *font);
            value(&same.collect::<Vec<_>>())
        };
        values.push(next);
    }
    values
}

/// The sizes of the lines in their order, each once: `setting font size=N` for `--font-size`,
/// `choosing font size=N` for the automatic one (FR-TXT-04).
pub(crate) fn size_events(fonts: &[Rc<FontSettings>], automatic: FontSize) -> Vec<RenderEvent> {
    let mut events: Vec<RenderEvent> = Vec::new();
    for font in fonts {
        let event = RenderEvent::Text(if font.size.is_automatic() {
            TextEvent::ChoosingFontSize(automatic)
        } else {
            TextEvent::SettingFontSize(font.size)
        });
        if !events.contains(&event) {
            events.push(event);
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol_fonts::SymbolFonts;

    fn font(name: &str, points: u32) -> Rc<FontSettings> {
        Rc::new(FontSettings {
            font: name.into(),
            code_font: String::new(),
            symbol_fonts: SymbolFonts::default(),
            size: FontSize::points(points),
        })
    }

    #[test]
    fn fr_txt_01_tabs_in_the_path_of_an_image_stay() {
        // FR-MD-05: a tab belongs to the name of the file
        let line = "a\t![x](<b\tc.png>)\t`![](<d\te>)`\t\\![](<f\tg>)";
        let markdown = "a ![x](<b\tc.png>) `![](<d e>)` \\![](<f g>)";
        assert_eq!(tabs_as_spaces(line, true, false), markdown);
        assert_eq!(tabs_as_spaces(line, false, false), line.replace('\t', " "));
        let formula = "$![](<a\tb>)$![](<a\tb>)";
        assert_eq!(
            tabs_as_spaces(formula, true, true),
            "$![](<a b>)$![](<a\tb>)"
        );
    }

    #[test]
    fn q_214_lines_with_the_same_font_share_a_value() {
        let fonts = [font("a", 8), font("b", 8), font("a", 8), font("a", 9)];
        let mut calls = 0;
        let values = by_font(&fonts, |indices| {
            calls += 1;
            indices.to_vec()
        });
        assert_eq!(values, [vec![0, 2], vec![1], vec![0, 2], vec![3]]);
        assert_eq!(calls, 3);
        assert!(is_mixed(&fonts) && !is_mixed(&fonts[..1]));
    }

    #[test]
    fn q_214_sizes_in_the_order_of_the_lines() {
        let fonts = [font("a", 14), font("a", 0), font("b", 14), font("b", 0)];
        let size = FontSize::points(8);
        assert_eq!(
            size_events(&fonts, size),
            [
                TextEvent::SettingFontSize(FontSize::points(14)),
                TextEvent::ChoosingFontSize(size),
            ]
            .map(RenderEvent::Text)
        );
        assert_eq!(largest(&fonts, size), FontSize::points(14));
        assert!(is_automatic(&fonts) && !is_automatic(&fonts[..1]));
    }
}
