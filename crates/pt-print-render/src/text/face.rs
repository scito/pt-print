// SPDX-License-Identifier: GPL-3.0-only
//! Faces of a font: ligatures, direction, and the characters that symbol fonts supply (FR-TXT-03,
//! FR-TXT-06).

use std::sync::Arc;

use skrifa::attribute::Style;
use skrifa::instance::{Location, Size};
use skrifa::raw::TableProvider;
use skrifa::string::StringId;
use skrifa::{GlyphId, MetadataProvider, Tag};
use swash::FontRef;
use swash::text::Codepoint;

use super::glyph::outline_commands;
use crate::bidi::Direction;
use crate::embedded::RobotoStyle;
use crate::font::FontData;
use crate::words::named;
use crate::{bidi, embedded};

/// `--ligatures`: which ligatures of the font a text gets (FR-TXT-06, M13.8, Q-202).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ligatures {
    /// Those the font applies by default (`liga`, `clig`, `calt`).
    #[default]
    Standard,
    /// Also the optional ones (`dlig`).
    All,
}

named!(Ligatures {
    "standard" => Standard,
    "all" => All,
});

/// A font face ready for measuring and drawing, with the ligatures its texts get: measuring and
/// drawing with the same face always agree.
#[derive(Debug, Clone)]
pub struct Face {
    data: FontData,
    pub(super) ligatures: Ligatures,
    /// The base direction of its lines (FR-EXT-18).
    pub(super) direction: Direction,
    /// The font as chosen, for messages (FR-TXT-03).
    pub(super) name: Arc<str>,
    /// If this is Roboto Mono: the face of Roboto for characters it lacks (FR-TXT-03, Q-217).
    pub(super) roboto: Option<RobotoStyle>,
    /// Whether the font has glyphs in color, which may lack an outline.
    color: bool,
    /// Where characters it lacks come from, in this order (Q-218).
    symbols: Arc<[SymbolSource]>,
}

/// An entry of `--symbol-fonts` with its face (FR-TXT-03, Q-218).
#[derive(Debug, Clone)]
pub(crate) enum SymbolSource {
    /// The embedded fonts.
    Embedded,
    /// A chosen font.
    Face(Face),
}

/// Where the glyph of a character comes from (FR-TXT-03).
enum Supply<'a> {
    /// The font, or an embedded one.
    Face(&'a Face),
    /// Left out: no font has it and it is invisible, or it is the skin tone of an emoji (Q-216).
    Invisible,
    /// No font has it.
    Missing,
}

/// Characters without ink and width that only affect others (`Default_Ignorable_Code_Point` of
/// Unicode), e.g. the variation selector in `⚠️`.
fn is_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}'
    )
}

/// The tables with glyphs in color.
const COLOR_TABLES: [Tag; 4] = [
    Tag::new(b"COLR"),
    Tag::new(b"CBDT"),
    Tag::new(b"sbix"),
    Tag::new(b"SVG "),
];

/// Whether glyph `id` has a picture in color and no outline.
fn is_only_color(font: &skrifa::FontRef<'_>, id: GlyphId) -> bool {
    let location = Location::default();
    let has_outline = font.outline_glyphs().get(id).is_some_and(|outline| {
        outline_commands(&outline, None, OUTLINE_TEST_PX, &location, 1.0).is_some()
    });
    !has_outline
        && (font.color_glyphs().get(id).is_some()
            || font
                .bitmap_strikes()
                .glyph_for_size(Size::unscaled(), id)
                .is_some()
            || font.svg().is_ok_and(|svg| svg.glyph_data(id).is_some()))
}

/// Size at which [`is_only_color`] looks for an outline; any size will do.
const OUTLINE_TEST_PX: f32 = 100.0;

/// Skin tones of emoji (Fitzpatrick modifiers).
fn is_skin_tone(character: char) -> bool {
    matches!(character, '\u{1f3fb}'..='\u{1f3ff}')
}

/// Whether a skin tone after `character` belongs to it (Q-216).
fn is_emoji(character: char) -> bool {
    !character.is_ascii()
        && !is_skin_tone(character)
        && embedded::emoji_face().is_some_and(|face| face.glyph_id(character).is_some())
}

/// The length in bytes of the sequence at the start of `text` that is composed with joiners
/// (`👨‍👩‍👧`) or tags (`🏴󠁧󠁢󠁷󠁬󠁳󠁿`), each part with an optional variation selector and skin tone; `None` if
/// there is none. Whether the characters are emoji is not checked.
fn joined_sequence(text: &str) -> Option<usize> {
    let mut characters = text.char_indices().peekable();
    let mut joined = false;
    loop {
        let (_, base) = characters.next()?;
        if base.is_ascii() || is_ignorable(base) {
            return None;
        }
        characters.next_if(|&(_, c)| c == '\u{fe0f}');
        characters.next_if(|&(_, c)| is_skin_tone(c));
        while characters
            .next_if(|&(_, c)| matches!(c, '\u{e0020}'..='\u{e007f}'))
            .is_some()
        {
            joined = true;
        }
        if characters.next_if(|&(_, c)| c == '\u{200d}').is_none() {
            let end = characters.peek().map_or(text.len(), |&(at, _)| at);
            return joined.then_some(end);
        }
        joined = true;
    }
}

impl Face {
    /// Wraps loaded font data.
    ///
    /// # Errors
    /// `None` if the data is not a usable font.
    pub fn new(data: FontData) -> Option<Self> {
        FontRef::from_index(&data.bytes, usize::try_from(data.index).ok()?)?;
        let roboto = skrifa::FontRef::from_index(&data.bytes, data.index)
            .ok()
            .filter(|font| {
                font.localized_strings(StringId::FAMILY_NAME)
                    .any(|name| name.chars().eq("Roboto Mono".chars()))
            })
            .map(|font| {
                let attributes = font.attributes();
                let weight = attributes.weight.value().max(f32::from(data.weight));
                RobotoStyle::new(weight, attributes.style != Style::Normal)
            });
        let color = skrifa::FontRef::from_index(&data.bytes, data.index).is_ok_and(|font| {
            COLOR_TABLES
                .iter()
                .any(|tag| font.table_data(*tag).is_some())
        });
        Some(Self {
            data,
            ligatures: Ligatures::default(),
            direction: Direction::default(),
            name: "".into(),
            roboto,
            color,
            symbols: Arc::new([SymbolSource::Embedded]),
        })
    }

    /// The same face with the font as chosen, for messages.
    #[must_use]
    pub fn with_name(self, name: &str) -> Self {
        Self {
            name: name.into(),
            ..self
        }
    }

    /// The same face with these ligatures.
    #[must_use]
    pub fn with_ligatures(self, ligatures: Ligatures) -> Self {
        Self { ligatures, ..self }
    }

    /// The same face for lines with this base direction (FR-EXT-18).
    #[must_use]
    pub(crate) fn with_direction(self, direction: Direction) -> Self {
        Self { direction, ..self }
    }

    /// The same face with other fonts for characters it lacks (FR-TXT-03, Q-218).
    #[must_use]
    pub(crate) fn with_symbols(self, symbols: Vec<SymbolSource>) -> Self {
        Self {
            symbols: symbols.into(),
            ..self
        }
    }

    pub(super) fn font_ref(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data.bytes, usize::try_from(self.data.index).ok()?)
    }

    pub(super) fn outline_font(&self) -> Option<skrifa::FontRef<'_>> {
        skrifa::FontRef::from_index(&self.data.bytes, self.data.index).ok()
    }

    /// The glyph of `character`; `None` if the font lacks it or has it only in color, which would
    /// print as an empty space (FR-TXT-03, Q-218).
    pub(crate) fn glyph_id(&self, character: char) -> Option<u32> {
        let font = self.outline_font()?;
        let id = font.charmap().map(character)?;
        (id != GlyphId::NOTDEF && !(self.color && is_only_color(&font, id))).then_some(id.to_u32())
    }

    /// The face that supplies `character`: this one, or if it lacks a character beyond ASCII, the
    /// first of `--symbol-fonts`. The embedded fonts are those for symbols, Roboto for Roboto Mono
    /// and Noto Emoji, in this order (FR-TXT-03, Q-213, Q-215, Q-217, Q-218); `None` if no font has
    /// it.
    pub(crate) fn supplying(&self, character: char) -> Option<&Self> {
        if self.glyph_id(character).is_some() {
            Some(self)
        } else if character.is_ascii() {
            None
        } else {
            let has = |face: &&Self| face.glyph_id(character).is_some();
            self.symbols.iter().find_map(|source| match source {
                // single Arabic letters would not join (FR-EXT-18)
                SymbolSource::Embedded if bidi::is_joined(character) => None,
                SymbolSource::Embedded => embedded::symbol_face(character)
                    .or_else(|| embedded::roboto_face(self.roboto?).filter(has))
                    .or_else(|| embedded::emoji_face().filter(has)),
                SymbolSource::Face(face) => Some(face).filter(has),
            })
        }
    }

    /// The length of the emoji sequence at the start of `text` (see [`joined_sequence`]) and the
    /// first of `--symbol-fonts` with all its characters, of the embedded ones Noto Emoji, which
    /// has it as one glyph (Q-216, Q-218); `None` if there is none, or if this font has all its
    /// characters.
    fn emoji_sequence(&self, text: &str) -> Option<(usize, &Self)> {
        let length = joined_sequence(text)?;
        let has_all = |face: &Self| {
            text[..length]
                .chars()
                .all(|c| is_ignorable(c) || face.glyph_id(c).is_some())
        };
        if has_all(self) {
            return None;
        }
        let emoji = self.symbols.iter().find_map(|source| {
            let face = match source {
                SymbolSource::Embedded => embedded::emoji_face()?,
                SymbolSource::Face(face) => face,
            };
            has_all(face).then_some(face)
        })?;
        Some((length, emoji))
    }

    /// The characters of `text` with their places and where their glyphs come from.
    fn supplies<'a>(
        &'a self,
        text: &'a str,
    ) -> impl Iterator<Item = (usize, char, Supply<'a>)> + 'a {
        let mut before = None;
        // the last visible character, for skin tones
        let mut base = None;
        let mut sequence: Option<(usize, &Self)> = None;
        text.char_indices().map(move |(at, character)| {
            if sequence.is_none_or(|(end, _)| at >= end) {
                sequence = self
                    .emoji_sequence(&text[at..])
                    .map(|(length, face)| (at + length, face));
            }
            if let Some((_, face)) = sequence {
                before = Some(character);
                base = None;
                return (at, character, Supply::Face(face));
            }
            // shaping joins a letter and its accent if the font has them as one character
            let joined = before
                .and_then(|before| char::compose(before, character))
                .filter(|&joined| self.glyph_id(joined).is_some());
            let variant = || {
                let font = self.outline_font()?;
                font.charmap().map_variant(before?, character)
            };
            let supply = if joined.is_some() || self.glyph_id(character).is_some() {
                Supply::Face(self)
            } else if is_ignorable(character) {
                if variant().is_some() {
                    Supply::Face(self)
                } else {
                    Supply::Invisible
                }
            } else if is_skin_tone(character) && base.is_some_and(is_emoji) {
                Supply::Invisible
            } else {
                self.supplying(character)
                    .map_or(Supply::Missing, Supply::Face)
            };
            before = joined.or(Some(character));
            if !is_ignorable(character) {
                base = Some(character);
            }
            (at, character, supply)
        })
    }

    /// The characters of `text` that no font has (FR-TXT-03, Q-210).
    pub(crate) fn missing<'a>(&'a self, text: &'a str) -> impl Iterator<Item = char> + 'a {
        self.supplies(text)
            .filter(|(_, _, supply)| matches!(supply, Supply::Missing))
            .map(|(_, character, _)| character)
    }

    /// `text` in parts set in one face each: this one, also for characters no font has, or an
    /// embedded font. Invisible characters no font has and skin tones are left out.
    pub(super) fn parts<'a>(&'a self, text: &'a str) -> Vec<(&'a Self, &'a str)> {
        if text.is_ascii() {
            return vec![(self, text)];
        }
        let mut parts: Vec<(&Self, &str)> = Vec::new();
        let (mut current, mut start) = (self, 0);
        for (at, character, supply) in self.supplies(text) {
            let (face, next) = match supply {
                Supply::Face(face) if std::ptr::eq(face, current) => continue,
                Supply::Missing if std::ptr::eq(self, current) => continue,
                Supply::Face(face) => (face, at),
                Supply::Missing => (self, at),
                Supply::Invisible => (current, at + character.len_utf8()),
            };
            parts.push((current, &text[start..at]));
            (current, start) = (face, next);
        }
        parts.push((current, &text[start..]));
        parts.retain(|(_, part)| !part.is_empty());
        parts
    }

    /// Width, height above and depth below the baseline of `character` in em (FR-TEX-03);
    /// `None` if the font lacks it.
    pub(crate) fn char_measures(&self, character: char) -> Option<(f32, f32, f32)> {
        let id = GlyphId::new(self.glyph_id(character)?);
        let font = self.outline_font()?;
        let location = font.axes().location([("wght", self.weight())]);
        let metrics = font.glyph_metrics(Size::new(1.0), &location);
        let bounds = metrics.bounds(id).unwrap_or_default();
        Some((
            metrics.advance_width(id)?,
            bounds.y_max.max(0.0),
            (-bounds.y_min).max(0.0),
        ))
    }

    /// Identifies the face and its weight in the hinting cache.
    pub(super) fn key(&self) -> (usize, u32, u16) {
        (
            self.data.bytes.as_ptr() as usize,
            self.data.index,
            self.data.weight,
        )
    }

    pub(super) fn weight(&self) -> f32 {
        f32::from(self.data.weight)
    }
}
