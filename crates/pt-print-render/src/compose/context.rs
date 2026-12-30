// SPDX-License-Identifier: GPL-3.0-only
//! What rendering needs besides the settings: fonts, images, events (FR-TXT-03).

use std::collections::HashMap;
use std::rc::Rc;

use super::message::{RenderError, RenderEvent, tolerated};
use crate::contents::Notes;
use crate::font::{FontError, FontProvider, FontSpec, NamedFont};
use crate::image::ImageSource;
use crate::line::LineFont;
use crate::math::{Formula, FormulaFonts};
use crate::settings::FontSettings;
use crate::symbol_fonts::{SymbolFont, SymbolFonts};
use crate::text::{Face, Ligatures, SymbolSource, TextEngine};

/// What rendering a job needs besides the job and the style.
pub(crate) struct Context<'a> {
    pub engine: &'a mut TextEngine,
    pub faces: &'a mut FaceCache,
    pub fonts: &'a mut dyn FontProvider,
    pub images: &'a mut dyn ImageSource,
    pub events: &'a mut Vec<RenderEvent>,
    /// `-f` (FR-CLI-14).
    pub force: bool,
    /// About the job being rendered, for the preview.
    pub notes: Notes,
}

/// What an attempt rendered, with events that are not reported yet.
pub(crate) struct Attempt<T> {
    pub value: T,
    events: Vec<RenderEvent>,
}

impl Context<'_> {
    /// Reports `error` as a warning with `-f` (FR-CLI-14).
    ///
    /// # Errors
    /// `error` without `-f`.
    pub fn tolerate(&mut self, error: impl Into<RenderError>) -> Result<(), RenderError> {
        let warning = tolerated(error.into(), self.force)?;
        self.events.push(RenderEvent::Forced(warning));
        Ok(())
    }

    /// As [`tolerate`](Self::tolerate), but the same warning only once per label.
    pub fn tolerate_once(&mut self, error: impl Into<RenderError>) -> Result<(), RenderError> {
        let warning = RenderEvent::Forced(tolerated(error.into(), self.force)?);
        if !self.events.contains(&warning) {
            self.events.push(warning);
        }
        Ok(())
    }

    /// Renders apart from the label, for a result that may be dropped or replaced. If it fails, its
    /// events are reported.
    pub fn attempt<T>(
        &mut self,
        render: impl FnOnce(&mut Context<'_>) -> Result<T, RenderError>,
    ) -> Result<Attempt<T>, RenderError> {
        let (result, events) = self.apart(render);
        match result {
            Ok(value) => Ok(Attempt { value, events }),
            Err(error) => {
                self.events.extend(events);
                Err(error)
            }
        }
    }

    /// Renders only to measure the result; nothing but its fonts is reported.
    pub fn probe<T>(
        &mut self,
        render: impl FnOnce(&mut Context<'_>) -> Result<T, RenderError>,
    ) -> Result<T, RenderError> {
        self.apart(render).0
    }

    /// The result of the attempt, which is part of the label.
    pub fn keep<T>(&mut self, attempt: Attempt<T>) -> T {
        self.events.extend(attempt.events);
        attempt.value
    }

    /// The result of the attempt, which is rendered once more in another way: this reports the font
    /// sizes again.
    pub fn replace<T>(&mut self, attempt: Attempt<T>) -> T {
        let events = attempt.events.into_iter();
        self.events
            .extend(events.filter(|event| !event.is_font_size()));
        attempt.value
    }

    fn apart<T>(
        &mut self,
        render: impl FnOnce(&mut Context<'_>) -> Result<T, RenderError>,
    ) -> (Result<T, RenderError>, Vec<RenderEvent>) {
        let mut events = Vec::new();
        let result = render(&mut Context {
            engine: self.engine,
            faces: self.faces,
            fonts: self.fonts,
            images: self.images,
            events: &mut events,
            force: self.force,
            notes: Notes::default(),
        });
        // a font is loaded and reported only once, so also for the attempts after this one
        let (fonts, events) = events.into_iter().partition(RenderEvent::is_font);
        self.events.extend::<Vec<_>>(fonts);
        (result, events)
    }

    /// The face for a font, loaded on first use, with the fonts for characters it lacks and
    /// the ligatures of the text block (FR-TXT-03, FR-TXT-06).
    pub fn face(
        &mut self,
        font: &NamedFont,
        symbols: &SymbolFonts,
        ligatures: Ligatures,
    ) -> Result<Face, RenderError> {
        let face = self
            .faces
            .with_symbols(font, symbols, self.fonts, self.events)?;
        Ok(face.with_name(&font.name).with_ligatures(ligatures))
    }

    /// The regular face of `font` with the ligatures of the text block.
    pub fn line_font(
        &mut self,
        font: &Rc<FontSettings>,
        ligatures: Ligatures,
    ) -> Result<LineFont, RenderError> {
        Ok(LineFont {
            settings: Rc::clone(font),
            face: self.face(&NamedFont::text(&font.font)?, &font.symbol_fonts, ligatures)?,
        })
    }

    /// The formula `tex`, laid out on first use; characters missing in the fonts for formulas
    /// come from `font`, first from `--font`, then from `--symbol-fonts` (FR-TEX-03).
    pub fn formula(&mut self, tex: &str, font: &FontSettings) -> Result<Rc<Formula>, RenderError> {
        let (font, symbols) = (NamedFont::text(&font.font)?, &font.symbol_fonts);
        let key = (tex.to_owned(), font.spec.clone(), symbols.clone());
        if let Some(formula) = self.faces.formulas.get(&key) {
            return Ok(Rc::clone(formula));
        }
        // single characters, no ligatures
        let face = self.face(&font, symbols, Ligatures::Standard)?;
        let formula = Rc::new(Formula::new(tex, &face, &mut self.faces.formula_fonts)?);
        self.faces.formulas.insert(key, Rc::clone(&formula));
        Ok(formula)
    }
}

/// Faces by font and formulas by their text and font; each font is looked up once per label.
#[derive(Default)]
pub(crate) struct FaceCache {
    faces: HashMap<FontSpec, Face>,
    /// With the faces of `--symbol-fonts`.
    with_symbols: HashMap<(FontSpec, SymbolFonts), Face>,
    formulas: HashMap<(String, FontSpec, SymbolFonts), Rc<Formula>>,
    formula_fonts: FormulaFonts,
}

impl FaceCache {
    fn get(
        &mut self,
        font: &NamedFont,
        fonts: &mut dyn FontProvider,
        events: &mut Vec<RenderEvent>,
    ) -> Result<Face, RenderError> {
        if let Some(face) = self.faces.get(&font.spec) {
            return Ok(face.clone());
        }
        let face = load_face(font, fonts, events)?;
        self.faces.insert(font.spec.clone(), face.clone());
        Ok(face)
    }

    /// The face of `font` with those of `symbols`; each has to exist, also if no character needs
    /// it (Q-218).
    fn with_symbols(
        &mut self,
        font: &NamedFont,
        symbols: &SymbolFonts,
        fonts: &mut dyn FontProvider,
        events: &mut Vec<RenderEvent>,
    ) -> Result<Face, RenderError> {
        let key = (font.spec.clone(), symbols.clone());
        if let Some(face) = self.with_symbols.get(&key) {
            return Ok(face.clone());
        }
        let face = self.get(font, fonts, events)?;
        let sources = symbols
            .entries()
            .iter()
            .map(|entry| match entry {
                SymbolFont::Embedded => Ok(SymbolSource::Embedded),
                SymbolFont::Font(font) => {
                    let face = self.get(&NamedFont::text(font)?, fonts, events)?;
                    Ok(SymbolSource::Face(face))
                }
            })
            .collect::<Result<Vec<_>, RenderError>>()?;
        let face = face.with_symbols(sources);
        self.with_symbols.insert(key, face.clone());
        Ok(face)
    }
}

pub(super) fn load_face(
    NamedFont { spec, name }: &NamedFont,
    fonts: &mut dyn FontProvider,
    events: &mut Vec<RenderEvent>,
) -> Result<Face, RenderError> {
    if matches!(spec, FontSpec::Name { .. }) && !fonts.lookup_available() {
        events.push(RenderEvent::FontLookupUnavailable);
    }
    let data = fonts.load(spec)?;
    if let Some(family) = &data.closest_in {
        events.push(RenderEvent::ClosestFont {
            font: name.clone(),
            family: family.clone(),
        });
    }
    if let Some(path) = &data.path {
        events.push(RenderEvent::UsingFontFile(path.clone()));
    }
    Face::new(data)
        .map(|face| face.with_name(name))
        .ok_or_else(|| RenderError::Font(FontError::NotFound(name.clone())))
}
