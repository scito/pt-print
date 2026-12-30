// SPDX-License-Identifier: GPL-3.0-only
//! Text blocks (FR-TXT-04…06): shaping with `swash`, outlines and hinting with `skrifa`,
//! rasterization with `zeno`, font size search and line layout.
//!
//! Coordinates follow libgd: the origin is the start of the baseline, y grows downwards. A
//! [`TextBox`] is the bounding rectangle of the inked pixels of a string drawn at the origin.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use skrifa::attribute::Style;
use skrifa::instance::{Location, Size};
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlineGlyph, OutlineGlyphCollection,
    OutlineGlyphFormat, OutlinePen, SmoothMode,
};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::head;
use skrifa::string::StringId;
use skrifa::{GlyphId, MetadataProvider, Tag};
use swash::FontRef;
use swash::shape::cluster::Glyph;
use swash::shape::{Direction as ShapeDirection, ShapeContext};
use swash::text::{Codepoint, Script};
use swash::zeno::{Command, Fill, Format, Mask, Placement, Stroke, Transform, Vector};

use crate::bidi::{self, Direction};
use crate::bitmap::Bitmap;
use crate::embedded::{self, RobotoStyle};
use crate::font::FontData;
use crate::font_size::FontSize;
use crate::length::Length;
use crate::line::{self, LineFont};
use crate::resolution::Resolution;
use crate::vertical::{self, Frame, LineInk, Measures, Problems, VBox, Vertical};

/// Appended to each line for the font size search, so that every line gets the same ascenders
/// and descenders (FR-TXT-04).
pub const MEASURE_SUFFIX: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnoprqstuvwxyz{|}~";

/// Smallest font size in whole points tried by the automatic search (FR-TXT-04).
pub const MIN_FONT_SIZE: u32 = 4;

/// Safety limit of the automatic search in whole points; far above any tape width.
const MAX_FONT_SIZE: u32 = 1000;

/// Step of the second stage of the automatic search: 0.1 pt (FR-TXT-04, M9.11).
const SEARCH_STEP: u32 = 10;

/// Default of `--text-threshold`: coverage in percent from which a dot of text is black, as libgd
/// (8 levels, black from level 4, FR-TXT-06).
pub const DEFAULT_TEXT_THRESHOLD: u8 = 44;

/// Default of `--text-threshold` in high resolution: lower, so that text keeps about the weight of
/// the normal resolution (FR-TXT-06, provisional until device test T2).
pub const DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION: u8 = 36;

/// Largest `--text-threshold` (FR-TXT-06).
pub const MAX_TEXT_THRESHOLD: u8 = 100;

/// Character whose top edge is the cap height of `--vbox cap` (FR-TXT-07).
pub(crate) const CAP_REFERENCE: &str = "H";

/// Character whose bottom edge defines the baseline (FR-TXT-05).
pub(crate) const BASELINE_REFERENCE: &str = "z";

/// Bounding rectangle of the inked pixels relative to the baseline origin (y down).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextBox {
    /// Leftmost pixel column.
    pub left: i32,
    /// Topmost pixel row (negative above the baseline).
    pub top: i32,
    /// One past the rightmost column.
    pub right: i32,
    /// One past the lowest row.
    pub bottom: i32,
}

impl TextBox {
    /// Width (`brect[2] − brect[0]` in libgd).
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    /// Height (`brect[1] − brect[5]` in libgd).
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub(crate) fn union(self, other: Self) -> Self {
        if self == Self::default() {
            return other;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

/// `--ligatures`: which ligatures of the font a text gets (FR-TXT-06, M13.8, Q-202).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ligatures {
    /// Those the font applies by default (`liga`, `clig`, `calt`).
    #[default]
    Standard,
    /// Also the optional ones (`dlig`).
    All,
}

impl Ligatures {
    /// Parses the value of `--ligatures` (case-sensitive); `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "standard" => Some(Self::Standard),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

/// A font face ready for measuring and drawing, with the ligatures its texts get: measuring and
/// drawing with the same face always agree.
#[derive(Debug, Clone)]
pub struct Face {
    data: FontData,
    ligatures: Ligatures,
    /// The base direction of its lines (FR-EXT-18).
    direction: Direction,
    /// The font as chosen, for messages (FR-TXT-03).
    name: Arc<str>,
    /// If this is Roboto Mono: the face of Roboto for characters it lacks (FR-TXT-03, Q-217).
    roboto: Option<RobotoStyle>,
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

    fn font_ref(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data.bytes, usize::try_from(self.data.index).ok()?)
    }

    fn outline_font(&self) -> Option<skrifa::FontRef<'_>> {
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
    fn parts<'a>(&'a self, text: &'a str) -> Vec<(&'a Self, &'a str)> {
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
    fn key(&self) -> (usize, u32, u16) {
        (
            self.data.bytes.as_ptr() as usize,
            self.data.index,
            self.data.weight,
        )
    }

    fn weight(&self) -> f32 {
        f32::from(self.data.weight)
    }
}

/// Measures and draws text; keeps the shaping context and the hinting instances.
pub struct TextEngine {
    shape: ShapeContext,
    /// `--text-threshold` in percent; `None`: the default of the resolution (FR-TXT-06).
    threshold: Option<u8>,
    /// Hinting instances by face, weight and pixel size (the font size search measures often).
    hinting: HashMap<HintingKey, Option<HintingInstance>>,
    /// Characters no font has in the texts drawn so far, with the font as chosen, each once.
    missing: Vec<(char, Arc<str>)>,
}

/// Face (data address, index, weight) and pixel size in 1/64 px.
type HintingKey = ((usize, u32, u16), u32);

impl Default for TextEngine {
    fn default() -> Self {
        Self::with_threshold(None)
    }
}

/// A rasterized glyph: coverage (0–255) per pixel, row by row from the bottom, and its bottom
/// left pixel relative to the glyph origin (y up, as the outline).
struct GlyphMask {
    left: i32,
    bottom: i32,
    width: usize,
    coverage: Vec<u8>,
}

impl GlyphMask {
    /// `None` for an empty mask.
    fn new((coverage, placement): (Vec<u8>, Placement)) -> Option<Self> {
        (placement.width > 0 && placement.height > 0).then_some(Self {
            left: placement.left,
            bottom: placement.top,
            width: placement.width as usize,
            coverage,
        })
    }

    /// Calls `f` with every dot of at least `threshold`, the origin of the glyph at (`x`, `y`).
    fn for_each_dot(&self, threshold: u8, x: i32, y: i32, f: &mut impl FnMut(i32, i32)) {
        for (index, &coverage) in self.coverage.iter().enumerate() {
            if coverage < threshold {
                continue;
            }
            let (Ok(column), Ok(row)) = (
                i32::try_from(index % self.width),
                i32::try_from(index / self.width),
            ) else {
                continue;
            };
            f(x + self.left + column, y - (self.bottom + row + 1));
        }
    }
}

/// The outline of a glyph at `px`, hinted if `hinting` is given; `None` if it is empty.
fn outline_commands(
    outline: &OutlineGlyph<'_>,
    hinting: Option<&HintingInstance>,
    px: f32,
    location: &Location,
    along: f32,
) -> Option<Vec<Command>> {
    let settings = match hinting {
        Some(instance) => DrawSettings::hinted(instance, false),
        None => DrawSettings::unhinted(Size::new(px), location),
    };
    let mut path = PathPen {
        commands: Vec::new(),
        along,
    };
    (outline.draw(settings, &mut path).is_ok() && !path.commands.is_empty())
        .then_some(path.commands)
}

/// Samples per dot and direction in [`widened`].
const SAMPLES: i32 = 8;

/// The coverage of an outline widened by `by` dots, half of it on each side (FR-TEX-03). The
/// union of the area and of a stroke along its edge has no outline of its own, so it is counted
/// with [`SAMPLES`]² samples per dot.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
fn widened(commands: &[Command], by: f32, along: f32) -> Option<GlyphMask> {
    let scale = Transform::scale(SAMPLES as f32 * along, SAMPLES as f32);
    let masks = [
        Mask::new(commands)
            .style(Fill::NonZero)
            .transform(Some(scale))
            .format(Format::Alpha)
            .render(),
        Mask::new(commands)
            .style(Stroke::new(by))
            .transform(Some(scale))
            .format(Format::Alpha)
            .render(),
    ];
    let bounds = masks
        .iter()
        .filter(|(_, p)| p.width > 0 && p.height > 0)
        .map(|(_, p)| {
            (
                p.left.div_euclid(SAMPLES),
                p.top.div_euclid(SAMPLES),
                (p.left + p.width as i32 - 1).div_euclid(SAMPLES) + 1,
                (p.top + p.height as i32 - 1).div_euclid(SAMPLES) + 1,
            )
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
    let (left, bottom, right, top) = bounds;
    let width = (right - left) as usize;
    let samples = SAMPLES as usize;
    let mut black = vec![false; width * (top - bottom) as usize * samples * samples];
    for (coverage, p) in &masks {
        for (index, _) in coverage.iter().enumerate().filter(|(_, c)| **c >= 128) {
            let x = (p.left - left * SAMPLES) as usize + index % p.width as usize;
            let y = (p.top - bottom * SAMPLES) as usize + index / p.width as usize;
            black[y * width * samples + x] = true;
        }
    }
    let mut counts = vec![0usize; width * (top - bottom) as usize];
    for (index, _) in black.iter().enumerate().filter(|(_, b)| **b) {
        let (x, y) = (index % (width * samples), index / (width * samples));
        counts[y / samples * width + x / samples] += 1;
    }
    Some(GlyphMask {
        left,
        bottom,
        width,
        coverage: counts
            .into_iter()
            .map(|count| (count * 255 / (samples * samples)) as u8)
            .collect(),
    })
}

/// Collects an outline as a `zeno` path, x stretched along the tape (FR-PRN-07). y stays up: with
/// the orientation of the font the coverage is the one of `FreeType` (libgd, FR-TXT-06).
struct PathPen {
    commands: Vec<Command>,
    along: f32,
}

impl PathPen {
    fn point(&self, x: f32, y: f32) -> Vector {
        Vector::new(x * self.along, y)
    }
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        let to = self.point(x, y);
        self.commands.push(Command::MoveTo(to));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.point(x, y);
        self.commands.push(Command::LineTo(to));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (control, to) = (self.point(cx0, cy0), self.point(x, y));
        self.commands.push(Command::QuadTo(control, to));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (first, second, to) = (self.point(cx0, cy0), self.point(cx1, cy1), self.point(x, y));
        self.commands.push(Command::CurveTo(first, second, to));
    }

    fn close(&mut self) {
        self.commands.push(Command::Close);
    }
}

/// The threshold in percent: the given one unchanged, otherwise the default of `resolution`
/// (44, in high resolution 36; FR-TXT-06).
pub fn text_threshold(threshold: Option<u8>, resolution: Resolution) -> u8 {
    threshold.unwrap_or(if resolution.stretch() > 1 {
        DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION
    } else {
        DEFAULT_TEXT_THRESHOLD
    })
}

/// Coverage (0–255) from which a dot is black: `round(T · 255 / 100)` with `T` from
/// [`text_threshold`] (FR-TXT-06).
#[allow(clippy::cast_possible_truncation)]
pub fn coverage_threshold(threshold: Option<u8>, resolution: Resolution) -> u8 {
    let percent = u32::from(text_threshold(threshold, resolution).clamp(1, MAX_TEXT_THRESHOLD));
    ((percent * 255 * 2 + 100) / 200) as u8
}

impl std::fmt::Debug for TextEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextEngine").finish_non_exhaustive()
    }
}

/// The pixel size follows the resolution across the tape; along the tape the outlines are
/// scaled by the stretch of the resolution before rasterization (FR-PRN-07).
#[allow(clippy::cast_precision_loss)]
fn stretch(resolution: Resolution) -> f32 {
    resolution.stretch() as f32
}

impl TextEngine {
    /// A new engine with the default threshold.
    pub fn new() -> Self {
        Self::default()
    }

    /// A new engine with `--text-threshold` in percent; `None` for the default of the resolution
    /// (FR-TXT-06).
    pub fn with_threshold(threshold: Option<u8>) -> Self {
        Self {
            shape: ShapeContext::new(),
            threshold,
            hinting: HashMap::new(),
            missing: Vec::new(),
        }
    }

    /// The characters no font has in the texts drawn since the last call, each once per font
    /// (FR-TXT-03, Q-210): [`TextError::NoGlyph`].
    pub(crate) fn take_missing(&mut self) -> Vec<TextError> {
        let missing = std::mem::take(&mut self.missing).into_iter();
        missing
            .map(|(character, font)| TextError::NoGlyph {
                character,
                font: font.to_string(),
            })
            .collect()
    }

    /// Calls `f` with the mask and the pixel origin of every glyph of `text` (FR-TXT-06): lines
    /// are shaped by `swash`, every glyph origin is rounded to a whole dot, the outline is hinted
    /// across the tape and stretched along it. Characters the font lacks come from the embedded
    /// fonts for symbols (Q-213).
    fn for_each_glyph(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
        mut f: impl FnMut(&GlyphMask, i32, i32),
    ) {
        let mut pen = 0.0f32;
        let at = (size, resolution);
        if !bidi::needs_order(text, face.direction) {
            let shaping = (face.ligatures, false, Script::Latin);
            for (face, text) in face.parts(text) {
                self.for_each_glyph_of_part(face, text, at, shaping, &mut pen, &mut f);
            }
            return;
        }
        for run in bidi::visual_runs(text, face.direction) {
            let shaping = (face.ligatures, run.rtl, run.script);
            let mut parts = face.parts(&run.text);
            if run.rtl {
                parts.reverse();
            }
            for (face, text) in parts {
                self.for_each_glyph_of_part(face, text, at, shaping, &mut pen, &mut f);
            }
        }
    }

    /// The glyphs of a part of a line in one face from `pen` on, which moves to its end.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn for_each_glyph_of_part(
        &mut self,
        face: &Face,
        text: &str,
        (size, resolution): (FontSize, Resolution),
        (ligatures, rtl, script): (Ligatures, bool, Script),
        pen: &mut f32,
        f: &mut impl FnMut(&GlyphMask, i32, i32),
    ) {
        let (Some(font), Some(outline_font)) = (face.font_ref(), face.outline_font()) else {
            return;
        };
        let outlines = outline_font.outline_glyphs();
        let px = pixel_size(&outline_font, &outlines, size.to_px(resolution.across));
        let along = stretch(resolution);
        let variations = [("wght", face.weight())];
        let mut glyphs = Vec::new();
        let mut shaper = self
            .shape
            .builder(font)
            .size(px)
            .script(script)
            .direction(if rtl {
                ShapeDirection::RightToLeft
            } else {
                ShapeDirection::LeftToRight
            })
            .variations(variations.iter().copied())
            .features((ligatures == Ligatures::All).then_some(("dlig", 1)))
            .build();
        shaper.add_str(text);
        // `swash` keeps the reading order of the clusters also from right to left (FR-EXT-18);
        // within a cluster the glyphs stay in order, for the marks.
        let mut clusters: Vec<Vec<Glyph>> = Vec::new();
        shaper.shape_with(|cluster| clusters.push(cluster.glyphs.to_vec()));
        if rtl {
            clusters.reverse();
        }
        for glyph in clusters.into_iter().flatten() {
            glyphs.push((glyph.id, (*pen + glyph.x) * along, glyph.y));
            *pen += glyph.advance;
        }
        let location = outline_font.axes().location(variations.iter().copied());
        let key = (face.key(), (px * 64.0).round() as u32);
        let hinting = self
            .hinting
            .entry(key)
            .or_insert_with(|| hinting_instance(&outlines, px, &location))
            .as_ref();
        for (id, x, y) in glyphs {
            let Some(outline) = outlines.get(GlyphId::new(u32::from(id))) else {
                continue;
            };
            let Some(commands) = outline_commands(&outline, hinting, px, &location, along) else {
                continue;
            };
            if let Some(mask) = GlyphMask::new(Mask::new(&commands[..]).render()) {
                f(&mask, x.round() as i32, -(y.round() as i32));
            }
        }
    }

    /// The black dots of one glyph at `px` pixels relative to its origin, for formulas
    /// (FR-TEX-03): rasterized as text; strokes of `hairline` em become at least 1 dot thick.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn for_each_dot_of_glyph(
        &mut self,
        face: &Face,
        id: u32,
        px: f32,
        resolution: Resolution,
        hairline: f32,
        f: impl FnMut(i32, i32),
    ) {
        let Some(font) = face.outline_font() else {
            return;
        };
        let outlines = font.outline_glyphs();
        let Some(outline) = outlines.get(GlyphId::new(id)) else {
            return;
        };
        let px = pixel_size(&font, &outlines, px);
        let location = font.axes().location([("wght", face.weight())]);
        let key = (face.key(), (px * 64.0).round() as u32);
        let hinting = self
            .hinting
            .entry(key)
            .or_insert_with(|| hinting_instance(&outlines, px, &location))
            .as_ref();
        if let Some(commands) = outline_commands(&outline, hinting, px, &location, 1.0) {
            let hairline = if hairline > 0.0 { hairline * px } else { 1.0 };
            self.for_each_dot_of_outline(&commands, resolution, hairline, f);
        }
    }

    /// The black dots of a filled outline in dots, y up, not stretched yet; strokes of `hairline`
    /// dots become at least 1 dot thick (FR-TEX-03).
    pub(crate) fn for_each_dot_of_outline(
        &self,
        commands: &[Command],
        resolution: Resolution,
        hairline: f32,
        mut f: impl FnMut(i32, i32),
    ) {
        let along = stretch(resolution);
        let mask = if hairline < 1.0 {
            widened(commands, 1.0 - hairline, along)
        } else {
            let transform = Some(Transform::scale(along, 1.0));
            GlyphMask::new(Mask::new(commands).transform(transform).render())
        };
        let threshold = coverage_threshold(self.threshold, resolution);
        if let Some(mask) = mask {
            mask.for_each_dot(threshold, 0, 0, &mut f);
        }
    }

    /// The black dots of every glyph of `text` relative to the baseline origin.
    #[allow(clippy::cast_possible_wrap)]
    fn for_each_dot(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
        mut f: impl FnMut(i32, i32),
    ) {
        let threshold = coverage_threshold(self.threshold, resolution);
        self.for_each_glyph(face, text, size, resolution, |mask, gx, gy| {
            mask.for_each_dot(threshold, gx, gy, &mut f);
        });
    }

    /// Bounding rectangle of the black dots of `text` at `size` points at `resolution`
    /// (libgd `brect`, FR-TXT-06: measured with the same rasterization as drawn).
    pub fn measure(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
    ) -> TextBox {
        let mut bounds = TextBox::default();
        self.for_each_dot(face, text, size, resolution, |x, y| {
            bounds = bounds.union(TextBox {
                left: x,
                top: y,
                right: x + 1,
                bottom: y + 1,
            });
        });
        bounds
    }

    /// Draws `text` in black with the baseline origin at (`x`, `y`); no antialiasing.
    #[allow(
        clippy::too_many_arguments,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss
    )]
    pub fn draw(
        &mut self,
        face: &Face,
        bitmap: &mut Bitmap,
        x: i32,
        y: i32,
        text: &str,
        size: FontSize,
        resolution: Resolution,
    ) {
        for character in face.missing(text) {
            let entry = (character, Arc::clone(&face.name));
            if !self.missing.contains(&entry) {
                self.missing.push(entry);
            }
        }
        self.for_each_dot(face, text, size, resolution, |dx, dy| {
            let (px, py) = (x + dx, y + dy);
            if px >= 0 && py >= 0 {
                bitmap.set(px as u32, py as u32, true);
            }
        });
    }

    /// Automatic font size whose measure text fits into `want_px` (FR-TXT-04, see
    /// [`find_size`](Self::find_size)).
    pub fn find_font_size(
        &mut self,
        face: &Face,
        line: &str,
        want_px: i64,
        resolution: Resolution,
    ) -> Option<FontSize> {
        let text = format!("{line}{MEASURE_SUFFIX}");
        self.find_size(
            want_px,
            FontSize::points(MIN_FONT_SIZE),
            None,
            |engine, size| i64::from(engine.measure(face, &text, size, resolution).height()),
        )
    }

    /// Automatic font size for which `height(size)` is at most `want_px`, in two stages
    /// (FR-TXT-04, FR-MD-06, M9.11): from `min` (`--min-font-size`, default 4 pt) up in whole
    /// points, as the C version, the size N before the first one that is too high; then N.1 …
    /// N.9 in steps of 0.1 pt, the size before the first one that is too high. Only sizes up to
    /// `max` (`--max-font-size`, FR-LAY-03; Q-144 (4): only sizes of this grid). `None` if `min`
    /// is already too high.
    pub fn find_size(
        &mut self,
        want_px: i64,
        min: FontSize,
        max: Option<FontSize>,
        mut height: impl FnMut(&mut Self, FontSize) -> i64,
    ) -> Option<FontSize> {
        let limit = max
            .unwrap_or(FontSize::points(MAX_FONT_SIZE))
            .as_centi_points();
        let mut fits = |engine: &mut Self, size: u32| {
            size <= limit && height(engine, FontSize::centi_points(size)) <= want_px
        };
        let point = FontSize::points(1).as_centi_points();
        let mut found = None;
        let mut size = min.as_centi_points();
        while fits(self, size) {
            found = Some(size);
            size += point;
        }
        let whole = found?;
        for step in 1..point / SEARCH_STEP {
            let size = whole + step * SEARCH_STEP;
            if !fits(self, size) {
                break;
            }
            found = Some(size);
        }
        found.map(FontSize::centi_points)
    }

    /// The measures of the font at `size` (FR-TXT-07): the normal line spacing N (ascender −
    /// descender + line gap, from the `OS/2` typo metrics if the font sets `USE_TYPO_METRICS`,
    /// otherwise from `hhea`), ascender and descender (rounded px, at the pixel size of
    /// [`measure`](Self::measure)), the top of `H` and the bottom of `z`.
    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn font_measures(
        &mut self,
        face: &Face,
        size: FontSize,
        resolution: Resolution,
    ) -> Measures {
        let cap_top = i64::from(self.measure(face, CAP_REFERENCE, size, resolution).top);
        let z_bottom = i64::from(
            self.measure(face, BASELINE_REFERENCE, size, resolution)
                .bottom,
        );
        let Some(font) = face.outline_font() else {
            return Measures {
                cap_top,
                z_bottom,
                ..Measures::default()
            };
        };
        let px = pixel_size(&font, &font.outline_glyphs(), size.to_px(resolution.across));
        let location = font.axes().location([("wght", face.weight())]);
        let metrics = font.metrics(Size::new(px), &location);
        Measures {
            normal: (metrics.ascent - metrics.descent + metrics.leading).round() as i64,
            ascent: metrics.ascent.round() as i64,
            descent: (-metrics.descent).round() as i64,
            cap_top,
            z_bottom,
            ..Measures::default()
        }
    }

    /// The measures of the lines of a block at the automatic size `size`: those of their font and
    /// of the measuring texts `texts` of all lines with the same font and size (FR-TXT-04,
    /// FR-TXT-07, Q-214).
    fn measures(
        &mut self,
        rows: &[Row],
        texts: &[String],
        size: FontSize,
        resolution: Resolution,
    ) -> Vec<Measures> {
        line::by_font(&fonts_of(rows), |same| {
            let row = &rows[same[0]];
            let size = row.font.size_at(size);
            let boxes: Vec<(i64, i64)> = same
                .iter()
                .map(|&index| {
                    let bounds = self.measure(&row.face, &texts[index], size, resolution);
                    (i64::from(bounds.top), i64::from(bounds.bottom))
                })
                .collect();
            self.font_measures(&row.face, size, resolution)
                .with_measuring_texts(boxes)
        })
    }

    /// Advance of `text` including trailing spaces: width of `text + "|"` minus width of `"|"`
    /// (FR-MD-06).
    pub fn advance(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
    ) -> i32 {
        let with_bar = self
            .measure(face, &format!("{text}|"), size, resolution)
            .right;
        with_bar - self.measure(face, "|", size, resolution).right
    }

    /// Bounding rectangle of runs in different faces set one after the other; each run starts at
    /// the [`advance`](Self::advance) of the previous ones (FR-MD-06, FR-MD-07).
    pub fn measure_runs(
        &mut self,
        runs: &[(Face, String)],
        size: FontSize,
        resolution: Resolution,
    ) -> TextBox {
        let mut bounds = TextBox::default();
        let mut pen = 0;
        for (face, text) in runs {
            let run = self.measure(face, text, size, resolution);
            if run != TextBox::default() {
                bounds = bounds.union(TextBox {
                    left: run.left + pen,
                    right: run.right + pen,
                    ..run
                });
            }
            pen += self.advance(face, text, size, resolution);
        }
        bounds
    }
}

/// The pixel size of the outlines: TrueType fonts with hinting instructions that demand integer
/// sizes (`head` flags bit 3) are scaled at the rounded size, as `FreeType` does; the automatic
/// hinter keeps the exact size (FR-TXT-06).
fn pixel_size(font: &skrifa::FontRef<'_>, outlines: &OutlineGlyphCollection<'_>, px: f32) -> f32 {
    let integer = outlines.format() == Some(OutlineGlyphFormat::Glyf)
        && outlines.prefer_interpreter()
        && font
            .head()
            .is_ok_and(|head| head.flags().contains(head::Flags::FORCE_INTEGER_PPEM));
    if integer { px.round() } else { px }
}

/// Hinting instance for normal hinting at `px` (FR-TXT-06); `None` if the font cannot be hinted,
/// it is then drawn unhinted.
fn hinting_instance(
    outlines: &OutlineGlyphCollection<'_>,
    px: f32,
    location: &Location,
) -> Option<HintingInstance> {
    let options = HintingOptions {
        engine: Engine::AutoFallback,
        target: SmoothMode::Normal.into(),
    };
    HintingInstance::new(outlines, Size::new(px), location, options).ok()
}

/// Alignment of the lines of a text block (FR-TXT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// Left (default).
    #[default]
    Left,
    /// Centered.
    Center,
    /// Right.
    Right,
}

impl Align {
    /// Parses `left`, `center`, `right` (case-sensitive like the C version); `None` for anything
    /// else, an error for the caller (Q-96). The CLI completes abbreviations (Q-187).
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "left" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// Parameters of a text block.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle<'a> {
    /// Tape width in pixels.
    pub print_width: u32,
    /// Render resolution (FR-PRN-07).
    pub resolution: Resolution,
    /// `-a`.
    pub align: Align,
    /// `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` (FR-TXT-07).
    pub vertical: Vertical,
    /// `--measure-extra`: added to the measuring text with `--vbox measure` (Q-141).
    pub measure_extra: &'a str,
    /// `-f`: errors of a block that does not fit become warnings (FR-CLI-14).
    pub force: bool,
    /// The image is exactly as high as the block at the chosen size (FR-TXT-07:
    /// `(lines − 1) · P + h`, no free space); `print_width` then only limits the automatic font
    /// size. For the unrotated block of `-r` and `--rotate-repeat` (FR-LAY-06, Q-147 (2)).
    pub compact: bool,
}

/// What happened while rendering text; the CLI turns it into output (FR-TXT-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEvent {
    /// `setting font size=N`.
    SettingFontSize(FontSize),
    /// `choosing font size=N`.
    ChoosingFontSize(FontSize),
    /// `--valign top`/`bottom` ignores `--line-distribution evenly`/`between` for a block
    /// (FR-TXT-07, Q-138).
    DistributionIgnored {
        /// The ignored distribution.
        distribution: crate::vertical::LineDistribution,
        /// The `--valign` that applies.
        valign: crate::vertical::VAlign,
    },
    /// Hebrew vowel points in this line may be misplaced (FR-EXT-18).
    VowelPoints(String),
    /// `-f`: an error that became a warning (FR-CLI-14, Q-131); with
    /// [`TextError::TooLarge`] the block is clipped.
    Forced(TextError),
}

/// Errors when rendering a text block.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextError {
    /// FR-TXT-03 (Q-210): neither the font nor the embedded fonts for symbols have a character.
    #[error("no glyph for '{}' (U+{:04X}) in font '{font}'", shown(*character), u32::from(*character))]
    NoGlyph {
        /// The character.
        character: char,
        /// The font as chosen, with its style.
        font: String,
    },
    /// FR-EXT-18: `--vertical` sets every letter on its own.
    #[error("letters of '{line}' are not joined with --vertical")]
    NotJoined {
        /// The line as given.
        line: String,
    },
    /// FR-EXT-18: the parts of Markdown and of texts with formulas are set from left to right.
    #[error("right-to-left text '{text}' is not supported with --{option}")]
    RightToLeft {
        /// The part of the text.
        text: String,
        /// `markdown` or `latex`.
        option: &'static str,
    },
    /// As [`TextError::RightToLeft`] for `--direction rtl`.
    #[error("--direction rtl is not supported with --{option}")]
    DirectionRtl {
        /// `markdown` or `latex`.
        option: &'static str,
    },
    /// FR-TXT-04.
    #[error("could not estimate needed font size")]
    FontSizeNotFound,
    /// FR-TXT-04 (M11.1, Q-135): several lines that do not fit even at the smallest size.
    #[error("{lines} lines do not fit on a tape of {print_width} px")]
    LinesDoNotFit {
        /// Number of text lines.
        lines: usize,
        /// Tape width in pixels.
        print_width: u32,
    },
    /// FR-TXT-07: a pixel is inked by two lines (1-based line numbers).
    #[error("lines {first} and {second} overlap")]
    LinesOverlap {
        /// The earlier line.
        first: usize,
        /// The later line.
        second: usize,
    },
    /// FR-LAY-09 (M12.4, Q-155): with `--vertical` a pixel is inked by two letters of a column
    /// (1-based numbers of the letters).
    #[error("letters {first} and {second} of '{line}' overlap")]
    LettersOverlap {
        /// The line of the column as given.
        line: String,
        /// The earlier letter.
        first: usize,
        /// The later letter.
        second: usize,
    },
    /// FR-TXT-07, Q-140: a pixel of a Markdown horizontal rule is inked by a text line
    /// (1-based number of the text line).
    #[error("horizontal rule overlaps line {line}")]
    RuleOverlaps {
        /// The text line.
        line: usize,
    },
    /// FR-LAY-02, FR-LAY-04 (M11.7, M11.8, Q-144 (2), Q-145 (2)): a text block longer than
    /// `--max-length` or `--fixed-length`.
    #[error(
        "text '{line}' is longer than --{option}: {} mm ({length} px), --{option} {} mm ({max_px} px)",
        mm(*length, *dpi),
        max_len_mm(*max_len, *dpi)
    )]
    TooLong {
        /// The first line of the block as given.
        line: String,
        /// `max-length` or `fixed-length`.
        option: &'static str,
        /// Length of the block in px.
        length: u32,
        /// The limit as given.
        max_len: Length,
        /// The limit in px.
        max_px: u32,
        /// The dpi along the tape.
        dpi: u32,
    },
    /// FR-LAY-05 (M11.9, Q-146 (2)): with `-W` a word longer than `--max-length` or `--fixed-length`.
    #[error(
        "word '{word}' is longer than --{option}: {} mm ({length} px), --{option} {} mm ({max_px} px)",
        mm(*length, *dpi),
        max_len_mm(*max_len, *dpi)
    )]
    WordTooLong {
        /// The first word that is too long.
        word: String,
        /// `max-length` or `fixed-length`.
        option: &'static str,
        /// Width of the word in px.
        length: u32,
        /// The limit as given.
        max_len: Length,
        /// The limit in px.
        max_px: u32,
        /// The dpi along the tape.
        dpi: u32,
    },
    /// FR-LAY-08 (M11.11, Q-148 (2)): no text space is left in the halves of a flag label.
    #[error(
        "flag label of {} mm ({length} px) is too short for a wrap area of {} mm ({wrap} px)",
        mm(*length, *dpi),
        mm(*wrap, *dpi)
    )]
    FlagTooShort {
        /// Length W of the flag in px.
        length: u32,
        /// Wrap area in px.
        wrap: u32,
        /// The dpi along the tape.
        dpi: u32,
    },
    /// FR-LAY-08 (M11.11, Q-148 (3)): a copy longer than the text space of its half.
    #[error(
        "text '{line}' is longer than half of the flag: {} mm ({length} px), half {} mm ({half} px)",
        mm(*length, *dpi),
        mm(*half, *dpi)
    )]
    LongerThanHalf {
        /// The first line of the block as given.
        line: String,
        /// Length of the copy in px.
        length: u32,
        /// The text space of a half in px.
        half: u32,
        /// The dpi along the tape.
        dpi: u32,
    },
    /// FR-TXT-05.
    #[error("Font size {size} too large for {lines} lines")]
    TooLarge {
        /// Font size.
        size: FontSize,
        /// Number of lines.
        lines: usize,
    },
}

/// `px` along the tape in mm with one decimal place (FR-LAY-02).
fn mm(px: u32, dpi: u32) -> String {
    format!("{:.1}", f64::from(px) * 25.4 / f64::from(dpi.max(1)))
}

/// `--max-length` in mm with one decimal place: as given, or from px.
fn max_len_mm(max_len: Length, dpi: u32) -> String {
    match max_len {
        Length::CentiMm(centi) => format!("{:.1}", f64::from(centi) / 100.0),
        Length::Px(px) => mm(px, dpi),
    }
}

/// `character` for a message; a control character as an escape, e.g. `\t`.
fn shown(character: char) -> String {
    if character.is_control() {
        character.escape_default().to_string()
    } else {
        character.to_string()
    }
}

impl TextError {
    /// No automatic font size fits `lines` lines on `print_width` px: with several lines the
    /// clearer message of M11.1 (FR-TXT-04, Q-135).
    pub fn not_found(lines: usize, print_width: u32) -> Self {
        if lines > 1 {
            Self::LinesDoNotFit { lines, print_width }
        } else {
            Self::FontSizeNotFound
        }
    }
}

/// A line of a text block without Markdown and its face.
pub(crate) struct Row {
    pub text: String,
    pub font: Rc<LineFont>,
    pub face: Face,
}

fn fonts_of(rows: &[Row]) -> Vec<Rc<LineFont>> {
    rows.iter().map(|row| Rc::clone(&row.font)).collect()
}

/// Renders a text block to an image of height `print_width` (FR-TXT-04, FR-TXT-05, FR-TXT-07).
///
/// # Errors
/// [`TextError`] if no font size fits, the block is too high or lines overlap.
pub(crate) fn render_text(
    engine: &mut TextEngine,
    rows: &[Row],
    style: &TextStyle,
    events: &mut Vec<TextEvent>,
) -> Result<Bitmap, TextError> {
    let count = rows.len().max(1);
    let fonts = fonts_of(rows);
    let print_width = i64::from(style.print_width);
    let across = style.resolution.across;
    let texts: Vec<String> = rows
        .iter()
        .map(|row| {
            format!(
                "{}{MEASURE_SUFFIX}{}",
                row.text,
                style.vertical.measuring_extra(style.measure_extra)
            )
        })
        .collect();
    let not_found = || TextError::not_found(count, style.print_width);
    if !line::is_automatic(&fonts) {
        let size = line::largest(&fonts, FontSize::AUTOMATIC);
        events.extend(line::size_events(&fonts, size));
        return render_forced(engine, rows, &texts, style, size, events);
    }
    if rows.is_empty() {
        return Err(not_found());
    }
    // FR-TXT-07: the largest size at which all lines fit with the minimum distance; with the
    // defaults the rule of FR-TXT-04.
    let mut size = engine
        .find_size(
            print_width,
            style.vertical.min_size(),
            style.vertical.max_font_size,
            |engine, size| {
                let measures = engine.measures(rows, &texts, size, style.resolution);
                style.vertical.block_height(&measures, across)
            },
        )
        .ok_or_else(not_found)?;
    let shrinks = style.vertical.shrinks() || line::is_mixed(&fonts);
    if !shrinks {
        events.extend(line::size_events(&fonts, size));
    }
    loop {
        match render_lines(engine, rows, &texts, style, size, &mut Problems::strict()) {
            Ok(bitmap) => {
                if shrinks {
                    events.extend(line::size_events(&fonts, size));
                }
                return Ok(bitmap);
            }
            // `font`, `cap`, lines of different sizes: smaller until the ink fits (Q-128, Q-139,
            // Q-214)
            Err(error) if shrinks && style.vertical.shrinkable(&error) => {
                match smaller(size, style.vertical.min_size()) {
                    Some(next) => size = next,
                    // `-f`: at 4 pt with warnings (FR-CLI-14)
                    None if style.force => break,
                    None => return Err(not_found()),
                }
            }
            Err(error) if style.force && vertical::forceable(&error) => break,
            Err(error) => return Err(error),
        }
    }
    if shrinks {
        events.extend(line::size_events(&fonts, size));
    }
    render_forced(engine, rows, &texts, style, size, events)
}

/// [`render_lines`] at `size`, with `-f` turning the errors of FR-CLI-14 into
/// [`TextEvent::Forced`].
fn render_forced(
    engine: &mut TextEngine,
    rows: &[Row],
    texts: &[String],
    style: &TextStyle,
    size: FontSize,
    events: &mut Vec<TextEvent>,
) -> Result<Bitmap, TextError> {
    let mut problems = Problems::new(style.force);
    let bitmap = render_lines(engine, rows, texts, style, size, &mut problems)?;
    events.extend(problems.into_found().into_iter().map(TextEvent::Forced));
    Ok(bitmap)
}

/// The next smaller automatic size, 0.1 pt less; `None` below `min`, the smallest size
/// (FR-TXT-04, `--min-font-size`).
pub(crate) fn smaller(size: FontSize, min: FontSize) -> Option<FontSize> {
    let next = size.as_centi_points().checked_sub(SEARCH_STEP)?;
    (next >= min.as_centi_points()).then_some(FontSize::centi_points(next))
}

/// The height of the image of a block: `print_width`, with [`TextStyle::compact`] the height of
/// the block at the measures of its lines (at least 1).
fn frame_height(style: &TextStyle, measures: &[Measures]) -> u32 {
    if !style.compact {
        return style.print_width;
    }
    let height = style
        .vertical
        .block_height(measures, style.resolution.across);
    u32::try_from(height.max(1)).unwrap_or(u32::MAX)
}

/// Lays out and draws the lines at the automatic size `size` (FR-TXT-05, FR-TXT-07).
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation
)]
fn render_lines(
    engine: &mut TextEngine,
    rows: &[Row],
    texts: &[String],
    style: &TextStyle,
    size: FontSize,
    problems: &mut Problems,
) -> Result<Bitmap, TextError> {
    let fonts = fonts_of(rows);
    let across = style.resolution.across;
    let boxes: Vec<TextBox> = rows
        .iter()
        .map(|row| {
            engine.measure(
                &row.face,
                &row.text,
                row.font.size_at(size),
                style.resolution,
            )
        })
        .collect();
    let length = boxes.iter().map(TextBox::width).max().unwrap_or(0).max(0);
    let heights = line::by_font(&fonts, |same| {
        let heights = same.iter().map(|&index| boxes[index].height());
        i64::from(heights.max().unwrap_or(0))
    });
    let measures = engine.measures(rows, texts, size, style.resolution);
    let height = frame_height(style, &measures);
    let print_width = i64::from(height);
    let inks: Vec<LineInk> = boxes
        .iter()
        .zip(measures.iter().zip(&heights))
        .map(|(bounds, (measures, max_height))| {
            let (top, bottom) = (i64::from(bounds.top), i64::from(bounds.bottom));
            match style.vertical.box_edges(measures) {
                None => LineInk::ink(top, bottom, bottom - measures.z_bottom, *max_height),
                Some((box_top, _)) => LineInk {
                    top,
                    bottom,
                    box_top,
                },
            }
        })
        .collect();
    let too_large = || TextError::TooLarge {
        size: line::largest(&fonts, size),
        lines: rows.len().max(1),
    };
    let placement = vertical::place_with(
        &style.vertical,
        &inks,
        &Frame::new(&style.vertical, print_width, &measures, &heights, across),
        too_large(),
        problems,
    )?;
    if style.vertical.vbox != VBox::Ink && !vertical::ink_fits(&placement, &inks, print_width) {
        problems.report(too_large())?;
    }

    let mut bitmap = Bitmap::new(length as u32, height);
    let overlap = style.vertical.may_overlap(&measures, across);
    let mut separate = Vec::new();
    for ((row, bounds), baseline) in rows.iter().zip(&boxes).zip(&placement.baselines) {
        let align_offset = match style.align {
            Align::Left => 0,
            Align::Center => (length - bounds.width()) / 2,
            Align::Right => length - bounds.width(),
        };
        let target = if overlap {
            separate.push(Bitmap::new(length as u32, height));
            separate.last_mut().unwrap_or(&mut bitmap)
        } else {
            &mut bitmap
        };
        engine.draw(
            &row.face,
            target,
            -bounds.left + align_offset,
            *baseline as i32,
            &row.text,
            row.font.size_at(size),
            style.resolution,
        );
    }
    vertical::join_lines_with(&mut bitmap, &separate, problems)?;
    Ok(bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::{FontProvider, FontSpec, SystemFonts};

    const DPI_180: Resolution = Resolution::square(180);

    fn roboto() -> Face {
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        Face::new(fonts.load(&FontSpec::parse("Roboto").unwrap()).unwrap()).unwrap()
    }

    fn style(print_width: u32) -> TextStyle<'static> {
        TextStyle {
            print_width,
            resolution: Resolution::square(180),
            align: Align::Left,
            vertical: Vertical::default(),
            measure_extra: "",
            force: false,
            compact: false,
        }
    }

    /// Lines in Roboto at `size`.
    fn rows(lines: &[&str], size: FontSize) -> Vec<Row> {
        let font = Rc::new(LineFont {
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            symbol_fonts: crate::SymbolFonts::default(),
            size,
        });
        let row = |line: &&str| Row {
            text: (*line).to_owned(),
            font: Rc::clone(&font),
            face: roboto(),
        };
        lines.iter().map(row).collect()
    }

    #[test]
    fn fr_plt_03_symbols_of_the_readme() {
        // Q-213: Roboto and the embedded fonts have all characters the README shows
        let roboto = roboto();
        let symbols = "°µΩ±×÷≈≠≤≥∞√²³½¼¾‰αβγδλπφΔΣΦ€£¥§©®™•·…–—„“«»←↑→↓↔↕↗↘↙↖⇄↻↺➜▲▼◀▶●○■□◆◇★☆\
                       ✓✔✗✘☐☑☒⚠⚡☢☣☠⚙⌂⌀∿☎✉♻♥❄☀✂♀♂⌘⌥⇧⏎⏻⏼🔒⏚⎓";
        for symbol in symbols.chars() {
            assert!(roboto.supplying(symbol).is_some(), "{symbol}");
        }
        // the font itself comes first; ASCII and unknown characters are not replaced
        assert!(std::ptr::eq(
            roboto.supplying('µ').unwrap(),
            &raw const roboto
        ));
        assert!(roboto.supplying('\u{7}').is_none() && roboto.supplying('一').is_none());
        let parts: Vec<&str> = roboto.parts("a→⇄ 一b✓").iter().map(|part| part.1).collect();
        assert_eq!(parts, ["a", "→⇄", " 一b", "✓"]);
    }

    /// The faces of `text` and the parts of it they set.
    fn parts_of<'a>(face: &'a Face, text: &'a str) -> Vec<(*const Face, &'a str)> {
        let parts = face.parts(text).into_iter();
        parts.map(|(face, part)| (&raw const *face, part)).collect()
    }

    /// The number of glyphs of `text` with ink.
    fn glyphs(face: &Face, text: &str) -> usize {
        let mut count = 0;
        let size = FontSize::points(20);
        TextEngine::new().for_each_glyph(face, text, size, DPI_180, |_, _, _| count += 1);
        count
    }

    #[test]
    fn fr_txt_03_emoji() {
        // Q-215: after the fonts for symbols, so that `🔒` stays as it was
        let roboto = roboto();
        let emoji: *const Face = embedded::emoji_face().unwrap();
        for character in "✅❌➕🔋🔌💡🔧🔑📞🚫🚿🛒🔥💧😀🙂".chars() {
            assert!(
                std::ptr::eq(roboto.supplying(character).unwrap(), emoji),
                "{character}"
            );
        }
        for character in ['🔒', '⚠', '✔', '→'] {
            assert!(!std::ptr::eq(roboto.supplying(character).unwrap(), emoji));
        }
    }

    #[test]
    fn fr_txt_03_glyphs_only_in_color() {
        // Q-218: they have no outline, so they count as missing; a space has neither
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/TestColor.ttf"
        );
        let mut fonts = SystemFonts::from_paths([] as [&str; 0]);
        let color = Face::new(fonts.load(&FontSpec::parse(file).unwrap()).unwrap()).unwrap();
        assert!(color.glyph_id('🔋').is_none());
        assert!(color.glyph_id('✓').is_some() && color.glyph_id(' ').is_some());
        assert!(std::ptr::eq(
            color.supplying('🔋').unwrap(),
            embedded::emoji_face().unwrap()
        ));
    }

    #[test]
    fn fr_txt_03_composed_emoji() {
        // Q-216: one glyph each, also with skin tones, tags and characters other fonts have
        let roboto = roboto();
        for sequence in [
            "👨\u{200d}👩\u{200d}👧",
            "👩🏽\u{200d}🔧",
            "❤\u{fe0f}\u{200d}🔥",
            "🏳\u{fe0f}\u{200d}🌈",
            "🧑🏻\u{200d}🤝\u{200d}🧑🏿",
            "🤷\u{200d}♂\u{fe0f}",
            "🇨🇭",
            "🏴\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
        ] {
            assert_eq!(glyphs(&roboto, sequence), 1, "{sequence}");
            let text = format!("a{sequence}b");
            let parts = parts_of(&roboto, &text);
            let emoji: *const Face = embedded::emoji_face().unwrap();
            assert_eq!(parts[1], (emoji, sequence));
            assert_eq!(parts.len(), 3, "{sequence}");
            assert_eq!(roboto.missing(&text).count(), 0);
        }
        // a joiner between other characters does not put them in the font for emoji
        assert_eq!(glyphs(&roboto, "→\u{200d}→"), 2);
        assert_eq!(glyphs(&roboto, "一\u{200d}一"), 2);
    }

    #[test]
    fn fr_txt_03_skin_tones() {
        // Q-216: left out after an emoji, also after a variation selector
        let roboto = roboto();
        for (given, same) in [("👍🏽", "👍"), ("👋🏿", "👋"), ("☝\u{fe0f}🏻", "☝")]
        {
            assert_eq!(parts_of(&roboto, given), parts_of(&roboto, same));
            assert_eq!(roboto.missing(given).count(), 0);
        }
        // on its own or after a letter it is a character
        assert_eq!(glyphs(&roboto, "🏽"), 1);
        assert_eq!(glyphs(&roboto, "a🏽"), 2);
    }

    #[test]
    fn fr_txt_03_roboto_for_roboto_mono() {
        // Q-217: in the weight and slant of the text, also for a file; only for Roboto Mono
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fonts/RobotoMono-BoldItalic.ttf"
        );
        for (name, bold, italic) in [
            ("Roboto Mono", false, false),
            ("Roboto Mono:bold", true, false),
            ("Roboto Mono:italic", false, true),
            ("Roboto Mono:bold:italic", true, true),
            (file, true, true),
        ] {
            let mono = Face::new(fonts.load(&FontSpec::parse(name).unwrap()).unwrap()).unwrap();
            let style = RobotoStyle::new(if bold { 700.0 } else { 400.0 }, italic);
            let expected: *const Face = embedded::roboto_face(style).unwrap();
            for character in ['₂', '⁵', '℃', '⅓', '₹'] {
                assert!(mono.glyph_id(character).is_none());
                let supplying = mono.supplying(character).unwrap();
                assert!(std::ptr::eq(supplying, expected), "{name} {character}");
            }
        }
        assert_eq!(roboto().roboto, None);
        assert_eq!(embedded::emoji_face().unwrap().roboto, None);
    }

    #[test]
    fn fr_txt_04_measure_grows_with_size() {
        let face = roboto();
        let mut engine = TextEngine::new();
        let small = engine.measure(&face, "Hg", FontSize::points(10), DPI_180);
        let large = engine.measure(&face, "Hg", FontSize::points(20), DPI_180);
        assert!(small.height() > 0 && large.height() > small.height());
        assert!(
            small.top < 0 && small.bottom > 0,
            "descender below the baseline: {small:?}"
        );
        assert_eq!(
            engine.measure(&face, "", FontSize::points(10), DPI_180),
            TextBox::default()
        );
        assert_eq!(
            engine
                .measure(&face, " ", FontSize::points(10), DPI_180)
                .width(),
            0
        );
    }

    #[test]
    fn fr_txt_04_font_size_search() {
        let face = roboto();
        let mut engine = TextEngine::new();
        let size = engine.find_font_size(&face, "Hallo", 76, DPI_180).unwrap();
        let text = format!("Hallo{MEASURE_SUFFIX}");
        assert!(engine.measure(&face, &text, size, DPI_180).height() <= 76);
        let next = FontSize::centi_points(size.as_centi_points() + 10);
        assert!(engine.measure(&face, &text, next, DPI_180).height() > 76);
        assert_eq!(engine.find_font_size(&face, "Hallo", 3, DPI_180), None);
    }

    #[test]
    fn fr_txt_04_minimum_over_lines_and_events() {
        let mut events = Vec::new();
        let image = render_text(
            &mut TextEngine::new(),
            &rows(&["a", "b"], FontSize::AUTOMATIC),
            &style(76),
            &mut events,
        )
        .unwrap();
        assert_eq!(image.height(), 76);
        assert!(matches!(
            events.as_slice(),
            [TextEvent::ChoosingFontSize(_)]
        ));
    }

    #[test]
    fn fr_txt_04_not_found_messages() {
        // M11.1, Q-135: one line keeps the message of the C version
        assert_eq!(
            TextError::not_found(1, 76).to_string(),
            "could not estimate needed font size"
        );
        assert_eq!(
            TextError::not_found(5, 76).to_string(),
            "5 lines do not fit on a tape of 76 px"
        );
    }

    #[test]
    fn fr_txt_05_too_large() {
        let error = render_text(
            &mut TextEngine::new(),
            &rows(&["Hg", "Hg"], FontSize::points(40)),
            &style(76),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Font size 40 too large for 2 lines");
    }

    #[test]
    fn fr_txt_05_length_is_widest_line_and_alignment() {
        let mut engine = TextEngine::new();
        let lines = rows(&["i", "WWWW"], FontSize::AUTOMATIC);
        for align in [Align::Left, Align::Center, Align::Right] {
            let image = render_text(
                &mut engine,
                &lines,
                &TextStyle { align, ..style(76) },
                &mut Vec::new(),
            )
            .unwrap();
            // first line: columns with ink in the upper half
            let ink: Vec<u32> = (0..image.width())
                .filter(|&x| (0..38).any(|y| image.get(x, y)))
                .collect();
            let (first, last) = (ink[0], ink[ink.len() - 1]);
            match align {
                Align::Left => assert!(first <= 1, "{first}"),
                Align::Right => assert!(last + 2 >= image.width(), "{last}"),
                Align::Center => {
                    let middle = u32::midpoint(first, last);
                    assert!(middle.abs_diff(image.width() / 2) <= 2, "{middle}");
                }
            }
        }
    }

    fn face(name: &str) -> Face {
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        Face::new(fonts.load(&FontSpec::parse(name).unwrap()).unwrap()).unwrap()
    }

    /// `text` drawn at the baseline (10, 40) of a 400 × 60 bitmap.
    fn drawn(engine: &mut TextEngine, face: &Face, text: &str, resolution: Resolution) -> Bitmap {
        let mut bitmap = Bitmap::new(400, 60);
        engine.draw(
            face,
            &mut bitmap,
            10,
            40,
            text,
            FontSize::points(9),
            resolution,
        );
        bitmap
    }

    fn dots(bitmap: &Bitmap) -> usize {
        (0..bitmap.height())
            .flat_map(|y| (0..bitmap.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| bitmap.get(x, y))
            .count()
    }

    #[test]
    fn fr_txt_06_coverage_threshold() {
        let high = Resolution::high(180);
        // Only the default depends on the resolution; a given value applies unchanged.
        assert_eq!(coverage_threshold(None, DPI_180), 112);
        assert_eq!(coverage_threshold(None, high), 92);
        for resolution in [DPI_180, high] {
            assert_eq!(coverage_threshold(Some(44), resolution), 112);
            assert_eq!(coverage_threshold(Some(100), resolution), 255);
            assert_eq!(coverage_threshold(Some(1), resolution), 3);
            assert_eq!(coverage_threshold(Some(0), resolution), 3);
        }
        assert_eq!(text_threshold(None, DPI_180), DEFAULT_TEXT_THRESHOLD);
        assert_eq!(
            text_threshold(None, high),
            DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION
        );
        assert_eq!(text_threshold(Some(30), high), 30);
    }

    #[test]
    fn fr_txt_06_lower_threshold_is_heavier() {
        let face = roboto();
        let counts: Vec<usize> = [20, DEFAULT_TEXT_THRESHOLD, 80]
            .into_iter()
            .map(|threshold| {
                let mut engine = TextEngine::with_threshold(Some(threshold));
                dots(&drawn(&mut engine, &face, "Hallo Welt", DPI_180))
            })
            .collect();
        assert!(counts[0] > counts[1] && counts[1] > counts[2], "{counts:?}");
        assert_eq!(
            dots(&drawn(&mut TextEngine::new(), &face, "Hallo Welt", DPI_180)),
            counts[1]
        );
    }

    #[test]
    fn fr_txt_06_glyphs_start_on_whole_dots() {
        // Every `l` gets the same dots: the origins are rounded, the advances are not.
        let face = roboto();
        let bitmap = drawn(&mut TextEngine::new(), &face, "llllllll", DPI_180);
        let columns: Vec<u32> = (0..bitmap.width())
            .filter(|&x| (0..bitmap.height()).any(|y| bitmap.get(x, y)))
            .collect();
        let mut stems = Vec::new();
        for &x in &columns {
            match stems.last_mut() {
                Some((_, end)) if *end + 1 == x => *end = x,
                _ => stems.push((x, x)),
            }
        }
        assert_eq!(stems.len(), 8, "{stems:?}");
        assert!(stems.iter().all(|(a, b)| b - a == stems[0].1 - stems[0].0));
    }

    #[test]
    fn fr_txt_06_integer_pixel_size_with_instructions() {
        // Both set head flags bit 3; only Roboto Mono has TrueType instructions (FreeType does
        // the same: the automatic hinter keeps the exact size).
        for (name, expected) in [("Roboto", 22.5), ("Roboto Mono", 23.0)] {
            let face = face(name);
            let font = face.outline_font().unwrap();
            let size = pixel_size(
                &font,
                &font.outline_glyphs(),
                FontSize::points(9).to_px(180),
            );
            assert!((size - expected).abs() < f32::EPSILON, "{name}: {size}");
        }
    }

    #[test]
    fn fr_txt_06_measure_matches_the_drawing() {
        let face = roboto();
        let mut engine = TextEngine::new();
        for resolution in [DPI_180, Resolution::high(180)] {
            let bitmap = drawn(&mut engine, &face, "Hg@", resolution);
            let ink: Vec<(u32, u32)> = (0..bitmap.height())
                .flat_map(|y| (0..bitmap.width()).map(move |x| (x, y)))
                .filter(|&(x, y)| bitmap.get(x, y))
                .collect();
            let bounds = engine.measure(&face, "Hg@", FontSize::points(9), resolution);
            let left = ink.iter().map(|p| p.0).min().unwrap();
            let right = ink.iter().map(|p| p.0).max().unwrap() + 1;
            let top = ink.iter().map(|p| p.1).min().unwrap();
            let bottom = ink.iter().map(|p| p.1).max().unwrap() + 1;
            #[allow(clippy::cast_possible_wrap)]
            let drawn_box = TextBox {
                left: left as i32 - 10,
                top: top as i32 - 40,
                right: right as i32 - 10,
                bottom: bottom as i32 - 40,
            };
            assert_eq!(bounds, drawn_box, "{resolution:?}");
        }
    }

    #[test]
    fn fr_txt_06_ligatures() {
        // Q-202: Roboto has fi, ffi, fl, ffl in `liga` and ff, st in `dlig`
        let standard = face("Roboto");
        let all = face("Roboto").with_ligatures(Ligatures::All);
        let mut engine = TextEngine::new();
        let mut same = |a: (&Face, &str), b: (&Face, &str)| {
            drawn(&mut engine, a.0, a.1, DPI_180) == drawn(&mut engine, b.0, b.1, DPI_180)
        };
        for (text, separate) in [("ff", "f\u{200c}f"), ("st", "s\u{200c}t")] {
            assert!(same((&standard, text), (&standard, separate)), "{text}");
            assert!(!same((&all, text), (&standard, text)), "{text}");
            assert!(same((&all, separate), (&standard, text)), "{text}");
        }
        for (text, separate) in [("fi", "f\u{200c}i"), ("fl", "f\u{200c}l")] {
            assert!(!same((&standard, text), (&standard, separate)), "{text}");
            assert!(same((&all, text), (&standard, text)), "{text}");
        }
        // a font without ligatures
        let mono = face("Roboto Mono");
        let mono_all = face("Roboto Mono").with_ligatures(Ligatures::All);
        assert!(same((&mono_all, "ffst"), (&mono, "ffst")));
    }

    #[test]
    fn fr_cli_04_align_values() {
        // the CLI completes abbreviations (Q-187)
        assert_eq!(Align::parse("c"), None);
        assert_eq!(Align::parse("center"), Some(Align::Center));
        assert_eq!(Align::parse("right"), Some(Align::Right));
        assert_eq!(Align::parse("left"), Some(Align::Left));
        assert_eq!(Align::parse("Center"), None);
    }
}
