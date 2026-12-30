// SPDX-License-Identifier: GPL-3.0-only
//! What rendering needs besides the settings: fonts, images, events (FR-TXT-03).

use std::collections::HashMap;
use std::rc::Rc;

use super::message::{RenderError, RenderEvent};
use crate::contents::Notes;
use crate::font::{FontError, FontProvider, FontSpec, display_name};
use crate::image::ImageSource;
use crate::math::{Formula, FormulaFonts};
use crate::symbol_fonts::{SymbolFont, SymbolFonts};
use crate::text::{Face, Ligatures, SymbolSource, TextEngine};

/// What rendering a job needs besides the job and the style.
pub(crate) struct Context<'a> {
    pub engine: &'a mut TextEngine,
    pub faces: &'a mut FaceCache,
    pub fonts: &'a mut dyn FontProvider,
    pub images: &'a mut dyn ImageSource,
    pub events: &'a mut Vec<RenderEvent>,
    /// About the job being rendered, for the preview.
    pub notes: Notes,
}

impl Context<'_> {
    /// The face for a font value, loaded on first use, with the fonts for characters it lacks and
    /// the ligatures of the text block (FR-TXT-03, FR-TXT-06).
    pub fn face(
        &mut self,
        font: &str,
        symbols: &SymbolFonts,
        ligatures: Ligatures,
    ) -> Result<Face, RenderError> {
        let face = self
            .faces
            .with_symbols(font, symbols, self.fonts, self.events)?;
        Ok(face.with_ligatures(ligatures))
    }

    /// The formula `tex`, laid out on first use; characters missing in the fonts for formulas
    /// come from `font` (`--font`), then from `symbols` (FR-TEX-03).
    pub fn formula(
        &mut self,
        tex: &str,
        font: &str,
        symbols: &SymbolFonts,
    ) -> Result<Rc<Formula>, RenderError> {
        let key = (tex.to_owned(), font.to_owned(), symbols.clone());
        if let Some(formula) = self.faces.formulas.get(&key) {
            return Ok(Rc::clone(formula));
        }
        // single characters, no ligatures
        let face = self.face(font, symbols, Ligatures::Standard)?;
        let formula = Rc::new(Formula::new(tex, &face, &mut self.faces.formula_fonts)?);
        self.faces.formulas.insert(key, Rc::clone(&formula));
        Ok(formula)
    }
}

/// Faces by font value and formulas by their text and font; each value is looked up once per label.
#[derive(Default)]
pub(crate) struct FaceCache {
    faces: HashMap<String, Face>,
    /// With the faces of `--symbol-fonts`.
    with_symbols: HashMap<(String, SymbolFonts), Face>,
    formulas: HashMap<(String, String, SymbolFonts), Rc<Formula>>,
    formula_fonts: FormulaFonts,
}

impl FaceCache {
    fn get(
        &mut self,
        font: &str,
        fonts: &mut dyn FontProvider,
        events: &mut Vec<RenderEvent>,
    ) -> Result<Face, RenderError> {
        if let Some(face) = self.faces.get(font) {
            return Ok(face.clone());
        }
        let face = load_face(font, fonts, events)?;
        self.faces.insert(font.to_owned(), face.clone());
        Ok(face)
    }

    /// The face of `font` with those of `symbols`; each has to exist, also if no character needs
    /// it (Q-218).
    fn with_symbols(
        &mut self,
        font: &str,
        symbols: &SymbolFonts,
        fonts: &mut dyn FontProvider,
        events: &mut Vec<RenderEvent>,
    ) -> Result<Face, RenderError> {
        let key = (font.to_owned(), symbols.clone());
        if let Some(face) = self.with_symbols.get(&key) {
            return Ok(face.clone());
        }
        let face = self.get(font, fonts, events)?;
        let sources = symbols
            .entries()
            .iter()
            .map(|entry| match entry {
                SymbolFont::Embedded => Ok(SymbolSource::Embedded),
                SymbolFont::Font(font) => self.get(font, fonts, events).map(SymbolSource::Face),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let face = face.with_symbols(sources);
        self.with_symbols.insert(key, face.clone());
        Ok(face)
    }
}

pub(super) fn load_face(
    font: &str,
    fonts: &mut dyn FontProvider,
    events: &mut Vec<RenderEvent>,
) -> Result<Face, RenderError> {
    let spec = FontSpec::parse(font)?;
    if matches!(spec, FontSpec::Name { .. }) && !fonts.lookup_available() {
        events.push(RenderEvent::FontLookupUnavailable);
    }
    let data = fonts.load(&spec)?;
    if let Some(family) = &data.closest_in {
        events.push(RenderEvent::ClosestFont {
            font: font.to_owned(),
            family: family.clone(),
        });
    }
    if let Some(path) = &data.path {
        events.push(RenderEvent::UsingFontFile(path.clone()));
    }
    Face::new(data)
        .map(|face| face.with_name(&display_name(font)))
        .ok_or_else(|| RenderError::Font(FontError::NotFound(font.to_owned())))
}
