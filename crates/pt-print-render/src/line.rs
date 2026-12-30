// SPDX-License-Identifier: GPL-3.0-only
//! The lines of a text block with their fonts and sizes (FR-TXT-07, Q-214). Lines with the same
//! font and size share their measures, so a block in one font and size is laid out as a whole.

use std::rc::Rc;

use crate::bidi::Direction;
use crate::compose::{LabelStyle, RenderEvent};
use crate::font_size::FontSize;
use crate::job::{FontSetting, TextBlock};
use crate::literal::plain;
use crate::symbol_fonts::SymbolFonts;
use crate::text::TextEvent;

/// `--font`, `--code-font`, `--symbol-fonts` and `--font-size` of a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LineFont {
    /// `--font`.
    pub font: String,
    /// `--code-font`.
    pub code_font: String,
    /// `--symbol-fonts`.
    pub symbol_fonts: SymbolFonts,
    /// `--font-size`; [`FontSize::AUTOMATIC`]: the common size of all such lines.
    pub size: FontSize,
}

impl LineFont {
    /// The size of the line if the automatic size of the block is `automatic`.
    pub(crate) fn size_at(&self, automatic: FontSize) -> FontSize {
        if self.size.is_automatic() {
            automatic
        } else {
            self.size
        }
    }
}

/// A line of a text block.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub text: String,
    pub font: Rc<LineFont>,
    /// `--direction`; fixed for the parts of a wrapped line (FR-EXT-18).
    pub direction: Direction,
}

/// The lines of `block`; `style` has the font before the first setting inside of it.
pub(crate) fn lines_of(block: &TextBlock, style: &LabelStyle) -> Vec<Line> {
    let mut font = Rc::new(LineFont {
        font: style.font.clone(),
        code_font: style.code_font.clone(),
        symbol_fonts: style.symbol_fonts.clone(),
        size: style.font_size,
    });
    let mut settings = block.fonts.iter().peekable();
    let mut lines = Vec::with_capacity(block.lines.len());
    for (index, text) in block.lines.iter().enumerate() {
        while let Some((_, setting)) = settings.next_if(|(from, _)| *from <= index) {
            let next = Rc::make_mut(&mut font);
            match setting {
                FontSetting::Font(font) => next.font.clone_from(font),
                FontSetting::CodeFont(font) => next.code_font.clone_from(font),
                FontSetting::SymbolFonts(fonts) => next.symbol_fonts.clone_from(fonts),
                FontSetting::Size(size) => next.size = *size,
            }
        }
        lines.push(Line {
            text: text.clone(),
            font: Rc::clone(&font),
            direction: style.vertical.direction,
        });
    }
    lines
}

/// The first line as given, for messages.
pub(crate) fn first_text(lines: &[Line]) -> String {
    lines
        .first()
        .map_or_else(String::new, |line| plain(&line.text))
}

/// The fonts of `lines`.
pub(crate) fn fonts(lines: &[Line]) -> Vec<Rc<LineFont>> {
    lines.iter().map(|line| Rc::clone(&line.font)).collect()
}

/// Whether a line has the automatic size.
pub(crate) fn is_automatic(fonts: &[Rc<LineFont>]) -> bool {
    fonts.is_empty() || fonts.iter().any(|font| font.size.is_automatic())
}

/// Whether the lines have different fonts or sizes.
pub(crate) fn is_mixed(fonts: &[Rc<LineFont>]) -> bool {
    fonts.windows(2).any(|pair| pair[0] != pair[1])
}

/// The largest size of the lines, for messages.
pub(crate) fn largest(fonts: &[Rc<LineFont>], automatic: FontSize) -> FontSize {
    let sizes = fonts.iter().map(|font| font.size_at(automatic));
    sizes
        .max_by_key(|size| size.as_centi_points())
        .unwrap_or(automatic)
}

/// One value per line, which lines with the same font and size share: `value` gets their indices.
pub(crate) fn by_font<T: Clone>(
    fonts: &[Rc<LineFont>],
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
pub(crate) fn size_events(fonts: &[Rc<LineFont>], automatic: FontSize) -> Vec<RenderEvent> {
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

    fn font(name: &str, points: u32) -> Rc<LineFont> {
        Rc::new(LineFont {
            font: name.into(),
            code_font: String::new(),
            symbol_fonts: SymbolFonts::default(),
            size: FontSize::points(points),
        })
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
