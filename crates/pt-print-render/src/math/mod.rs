// SPDX-License-Identifier: GPL-3.0-only
//! LaTeX formulas `$…$` in texts (chapter 4, FR-TEX): the delimiters, and a formula as glyphs,
//! lines and outlines that [`TextEngine`] draws like text. Parsing and layout come from a
//! library behind the adapter `ratex` (FR-TEX-04, ADR 0019).

mod delimiters;
mod ratex;

use std::collections::HashMap;

use swash::zeno::{Command, Vector};

pub use delimiters::split_lines;
pub(crate) use delimiters::{formula_length, has_formula, parse_plain};

use crate::font::{FontData, REGULAR_WEIGHT};
use crate::font_size::FontSize;
use crate::resolution::Resolution;
use crate::text::{Face, TextBox, TextEngine};
use ratex::{CharMeasures, Element, Rejected};

/// The main `KaTeX` font, whose name table gives the version of the fonts of formulas (FR-EXT-19).
pub(crate) fn katex_main_font() -> Option<std::sync::Arc<[u8]>> {
    ratex::main_font()
}

/// Thickness in em of the thin strokes of the fonts for formulas; they are drawn at least 1 dot
/// thick (FR-TEX-03, Q-157 (6)).
const HAIRLINE_EM: f32 = 0.04;

/// Errors of a formula.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MathError {
    /// FR-TEX-02: the library rejects the formula.
    #[error("invalid formula '{formula}': {reason}")]
    Invalid {
        /// The formula without `$`.
        formula: String,
        /// The message of the library.
        reason: String,
    },
    /// FR-TEX-02: `\color`, `\colorbox` ….
    #[error("colors are not supported in formulas")]
    Colors,
    /// FR-TEX-03: neither the fonts for formulas nor `--font` have the character.
    #[error("no glyph for '{character}' in formula '{formula}'")]
    NoGlyph {
        /// The character.
        character: char,
        /// The formula without `$`.
        formula: String,
    },
}

/// A part of a formula, in em relative to the start of the baseline, y down.
#[derive(Debug, Clone)]
enum Part {
    Glyph {
        face: Face,
        id: u32,
        x: f32,
        y: f32,
        scale: f32,
        /// Thin strokes of the font in em, see [`HAIRLINE_EM`]; 0 for characters from `--font`.
        hairline: f32,
    },
    Line {
        x: f32,
        y: f32,
        width: f32,
        thickness: f32,
    },
    Outline(Vec<Command>),
}

/// A laid out formula; independent of the font size.
#[derive(Debug, Clone)]
pub(crate) struct Formula {
    width: f32,
    parts: Vec<Part>,
}

/// A formula at one size: its dots relative to the start of the baseline (y down) and the
/// distance to the next section.
#[derive(Debug, Clone, Default)]
pub(crate) struct Drawn {
    pub dots: Vec<(i32, i32)>,
    pub advance: i32,
}

impl Drawn {
    /// Bounding rectangle of the dots.
    pub fn bounds(&self) -> TextBox {
        self.dots
            .iter()
            .fold(TextBox::default(), |bounds, &(x, y)| {
                bounds.union(TextBox {
                    left: x,
                    top: y,
                    right: x + 1,
                    bottom: y + 1,
                })
            })
    }
}

/// The fonts for formulas, loaded on first use; each once per label.
#[derive(Debug, Default)]
pub(crate) struct FormulaFonts(HashMap<String, Option<Face>>);

impl FormulaFonts {
    fn get(&mut self, name: &str) -> Option<&Face> {
        if !self.0.contains_key(name) {
            let face = ratex::font(name).and_then(|bytes| {
                Face::new(FontData {
                    bytes,
                    index: 0,
                    path: None,
                    weight: REGULAR_WEIGHT,
                    closest_in: None,
                })
            });
            self.0.insert(name.to_owned(), face);
        }
        self.0.get(name).and_then(Option::as_ref)
    }
}

impl Formula {
    /// Lays out `tex` (without `$`); characters the fonts for formulas lack come from
    /// `text_face` (`--font`) or the embedded fonts for symbols (FR-TEX-03, Q-213).
    ///
    /// # Errors
    /// [`MathError`].
    pub fn new(tex: &str, text_face: &Face, fonts: &mut FormulaFonts) -> Result<Self, MathError> {
        let layout = |fallback: &HashMap<char, CharMeasures>| {
            ratex::layout(tex, fallback).map_err(|rejected| match rejected {
                Rejected::Invalid(reason) => MathError::Invalid {
                    formula: tex.to_owned(),
                    reason,
                },
                Rejected::Colors => MathError::Colors,
            })
        };
        let mut fallback = HashMap::new();
        let mut laid = layout(&fallback)?;
        for element in &laid.elements {
            let Element::Glyph {
                font, character, ..
            } = element
            else {
                continue;
            };
            let known = fonts
                .get(font)
                .is_some_and(|face| face.glyph_id(*character).is_some());
            if known || character.is_whitespace() || fallback.contains_key(character) {
                continue;
            }
            let (width, height, depth) = text_face
                .supplying(*character)
                .and_then(|face| face.char_measures(*character))
                .ok_or_else(|| MathError::NoGlyph {
                    character: *character,
                    formula: tex.to_owned(),
                })?;
            fallback.insert(
                *character,
                CharMeasures {
                    width,
                    height,
                    depth,
                },
            );
        }
        if !fallback.is_empty() {
            // again with the measures of the characters from `--font`
            laid = layout(&fallback)?;
        }
        let mut parts = Vec::with_capacity(laid.elements.len());
        for element in laid.elements {
            match element {
                Element::Glyph {
                    font,
                    character,
                    x,
                    y,
                    scale,
                } => {
                    let own = fonts
                        .get(&font)
                        .and_then(|face| Some((face, face.glyph_id(character)?, HAIRLINE_EM)));
                    let glyph = own.or_else(|| {
                        let face = text_face.supplying(character)?;
                        Some((face, face.glyph_id(character)?, 0.0))
                    });
                    if let Some((face, id, hairline)) = glyph {
                        parts.push(Part::Glyph {
                            face: face.clone(),
                            id,
                            x,
                            y,
                            scale,
                            hairline,
                        });
                    }
                }
                Element::Line {
                    x,
                    y,
                    width,
                    thickness,
                } => parts.push(Part::Line {
                    x,
                    y,
                    width,
                    thickness,
                }),
                Element::Outline(commands) => parts.push(Part::Outline(commands)),
            }
        }
        Ok(Self {
            width: laid.width,
            parts,
        })
    }

    /// The dots at `size` (FR-TEX-03): glyphs as text (FR-TXT-06), origins on whole dots, lines
    /// at least 1 dot thick, outlines filled with the same threshold.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn draw(&self, engine: &mut TextEngine, size: FontSize, resolution: Resolution) -> Drawn {
        let em = size.to_px(resolution.across);
        let along = em * resolution.stretch() as f32;
        let mut dots = Vec::new();
        for part in &self.parts {
            match part {
                Part::Glyph {
                    face,
                    id,
                    x,
                    y,
                    scale,
                    hairline,
                } => {
                    let (gx, gy) = ((x * along).round() as i32, (y * em).round() as i32);
                    engine.for_each_dot_of_glyph(
                        face,
                        *id,
                        em * scale,
                        resolution,
                        *hairline,
                        |dx, dy| dots.push((gx + dx, gy + dy)),
                    );
                }
                Part::Line {
                    x,
                    y,
                    width,
                    thickness,
                } => {
                    let thick = (thickness * em).round().max(1.0);
                    let top = (y * em - thick / 2.0).round() as i32;
                    let start = (x * along).round() as i32;
                    let end = ((x + width) * along).round() as i32;
                    for dy in top..top + thick as i32 {
                        dots.extend((start..end).map(|dx| (dx, dy)));
                    }
                }
                Part::Outline(commands) => {
                    // y up, as the outlines of glyphs
                    let commands = scaled(commands, em, -em);
                    engine.for_each_dot_of_outline(
                        &commands,
                        resolution,
                        HAIRLINE_EM * em,
                        |dx, dy| dots.push((dx, dy)),
                    );
                }
            }
        }
        let mut drawn = Drawn {
            dots,
            advance: (self.width * along).round() as i32,
        };
        // a slanted first letter may start before the origin
        let before = -drawn.bounds().left.min(0);
        if before > 0 {
            for dot in &mut drawn.dots {
                dot.0 += before;
            }
            drawn.advance += before;
        }
        drawn
    }
}

fn scaled(commands: &[Command], x: f32, y: f32) -> Vec<Command> {
    let at = |v: Vector| Vector::new(v.x * x, v.y * y);
    commands
        .iter()
        .map(|command| match *command {
            Command::MoveTo(to) => Command::MoveTo(at(to)),
            Command::LineTo(to) => Command::LineTo(at(to)),
            Command::QuadTo(control, to) => Command::QuadTo(at(control), at(to)),
            Command::CurveTo(first, second, to) => Command::CurveTo(at(first), at(second), at(to)),
            Command::Close => Command::Close,
        })
        .collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
