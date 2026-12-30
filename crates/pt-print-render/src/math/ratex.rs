// SPDX-License-Identifier: GPL-3.0-only
//! Adapter to the `RaTeX` crates, the only file that uses them (FR-TEX-04, ADR 0019): parses and
//! lays out a formula and translates the result into the types of this module. Another library
//! means another adapter.

use std::collections::HashMap;
use std::sync::Arc;

use ratex_layout::{FallbackGlyphMetrics, LayoutOptions};
use ratex_types::color::Color;
use ratex_types::display_item::DisplayItem;
use ratex_types::math_style::MathStyle;
use ratex_types::path_command::PathCommand;
use swash::zeno::{Command, Vector};

/// Measures of a character in em: width, height above and depth below the baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CharMeasures {
    pub width: f32,
    pub height: f32,
    pub depth: f32,
}

/// Largest side of a formula in em; more would only use up memory (`\rule{1000000em}{1em}`).
const MAX_EM: f64 = 1000.0;

/// Why the library does not set a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Rejected {
    /// Unknown command, missing brace …, with the reason.
    Invalid(String),
    /// `\color`, `\colorbox` ….
    Colors,
}

/// One element of a formula, in em, relative to the start of the baseline, y down.
#[derive(Debug, Clone)]
pub(super) enum Element {
    Glyph {
        /// Name for [`font`]; a name without font means a character the fonts lack.
        font: String,
        character: char,
        x: f32,
        y: f32,
        scale: f32,
    },
    /// A horizontal line; `y` is its middle.
    Line {
        x: f32,
        y: f32,
        width: f32,
        thickness: f32,
    },
    /// A closed outline to fill.
    Outline(Vec<Command>),
}

/// A formula as the library lays it out.
#[derive(Debug, Clone)]
pub(super) struct Layout {
    /// Width in em.
    pub width: f32,
    pub elements: Vec<Element>,
}

/// The main font of formulas, for its version (FR-EXT-19).
pub(super) fn main_font() -> Option<Arc<[u8]>> {
    font("Main-Regular")
}

/// The font file of a font name of [`Element::Glyph`].
pub(super) fn font(name: &str) -> Option<Arc<[u8]>> {
    ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{name}.ttf")).map(|bytes| bytes.as_ref().into())
}

/// Parses and lays out `tex` in text style. `fallback`: measures of characters that the fonts
/// of the library lack.
pub(super) fn layout(
    tex: &str,
    fallback: &HashMap<char, CharMeasures>,
) -> Result<Layout, Rejected> {
    let invalid = |error: &dyn std::fmt::Display| Rejected::Invalid(error.to_string());
    let nodes = ratex_parser::parse(tex).map_err(|error| Rejected::Invalid(error.message))?;
    let options = LayoutOptions {
        style: MathStyle::Text,
        ..LayoutOptions::default()
    };
    let measures = fallback
        .iter()
        .map(|(&character, m)| {
            let metrics = FallbackGlyphMetrics {
                width: m.width.into(),
                height: m.height.into(),
                depth: m.depth.into(),
            };
            (character, metrics)
        })
        .collect();
    let tree = ratex_layout::layout_with_fallback_metrics(&nodes, &options, Arc::new(measures));
    ratex_layout::validate_layout(&tree).map_err(|error| invalid(&error))?;
    let list = ratex_layout::to_display_list(&tree);
    let fits = |side: f64| side.is_finite() && side.abs() <= MAX_EM;
    if ![list.width, list.height, list.depth].into_iter().all(fits) {
        return Err(Rejected::Invalid("formula too large".to_owned()));
    }
    let mut elements = Vec::with_capacity(list.items.len());
    for item in list.items {
        translate(item, list.height, &mut elements)?;
    }
    Ok(Layout {
        width: em(list.width),
        elements,
    })
}

#[allow(clippy::cast_possible_truncation)]
fn em(value: f64) -> f32 {
    value as f32
}

/// Appends `item` to `elements`; the library counts y from the top of the formula, `baseline`
/// em above the baseline.
fn translate(
    item: DisplayItem,
    baseline: f64,
    elements: &mut Vec<Element>,
) -> Result<(), Rejected> {
    let black = |color: Color| {
        if color == Color::BLACK {
            Ok(())
        } else {
            Err(Rejected::Colors)
        }
    };
    match item {
        DisplayItem::GlyphPath {
            x,
            y,
            scale,
            font,
            char_code,
            color,
        } => {
            black(color)?;
            elements.push(Element::Glyph {
                font,
                character: char::from_u32(char_code).unwrap_or(char::REPLACEMENT_CHARACTER),
                x: em(x),
                y: em(y - baseline),
                scale: em(scale),
            });
        }
        DisplayItem::Line {
            x,
            y,
            width,
            thickness,
            color,
            dashed: _,
        } => {
            black(color)?;
            elements.push(Element::Line {
                x: em(x),
                y: em(y - baseline),
                width: em(width),
                thickness: em(thickness),
            });
        }
        // only \colorbox and friends fill rectangles
        DisplayItem::Rect { .. } => return Err(Rejected::Colors),
        DisplayItem::Path {
            x,
            y,
            commands,
            fill: _,
            color,
        } => {
            black(color)?;
            let at = |px: f64, py: f64| Vector::new(em(x + px), em(y + py - baseline));
            // Every subpath is an outline of its own: their directions may differ.
            let mut outline = Vec::new();
            for command in commands {
                if matches!(command, PathCommand::MoveTo { .. }) && !outline.is_empty() {
                    elements.push(Element::Outline(std::mem::take(&mut outline)));
                }
                outline.push(match command {
                    PathCommand::MoveTo { x, y } => Command::MoveTo(at(x, y)),
                    PathCommand::LineTo { x, y } => Command::LineTo(at(x, y)),
                    PathCommand::QuadTo { x1, y1, x, y } => Command::QuadTo(at(x1, y1), at(x, y)),
                    PathCommand::CubicTo {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    } => Command::CurveTo(at(x1, y1), at(x2, y2), at(x, y)),
                    PathCommand::Close => Command::Close,
                });
            }
            if !outline.is_empty() {
                elements.push(Element::Outline(outline));
            }
        }
    }
    Ok(())
}
