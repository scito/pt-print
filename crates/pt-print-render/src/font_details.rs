// SPDX-License-Identifier: GPL-3.0-only
//! What `--list-fonts` shows about a font (FR-EXT-13, Q-235, Q-236): widths, group and characters,
//! read from its file.

use std::path::PathBuf;
use std::sync::OnceLock;

use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider};

/// Scripts and kinds of characters with typical characters; a font has one if it has all of them.
const CHARACTERS: &[(&str, &str)] = &[
    ("latin", "AZaz"),
    ("greek", "ΑΩαω"),
    ("cyrillic", "АЯая"),
    ("armenian", "ԱՖաֆ"),
    ("georgian", "აჰ"),
    ("hebrew", "את"),
    ("arabic", "ابي"),
    ("ethiopic", "ሀፐ"),
    ("syriac", "ܐܬ"),
    ("thaana", "ހށ"),
    ("devanagari", "अकह"),
    ("sinhala", "අකහ"),
    ("tamil", "அகஹ"),
    ("malayalam", "അകഹ"),
    ("bengali", "অকহ"),
    ("gurmukhi", "ਅਕਹ"),
    ("gujarati", "અકહ"),
    ("telugu", "అకహ"),
    ("kannada", "ಅಕಹ"),
    ("oriya", "ଅକହ"),
    ("thai", "กฮ"),
    ("lao", "ກຮ"),
    ("khmer", "កហ"),
    ("myanmar", "ကဟ"),
    ("tibetan", "ཀཧ"),
    ("han", "一人中"),
    ("hiragana", "あん"),
    ("katakana", "アン"),
    ("bopomofo", "ㄅㄩ"),
    ("hangul", "가힣"),
    ("mongolian", "ᠠᠨ"),
    ("cherokee", "ᎠᏴ"),
    ("braille", "⠁⠿"),
];

/// Kinds of characters that are no script; a font with one of them also has [`SYMBOLS`].
const KINDS: &[(&str, &str)] = &[("arrows", "←↑→"), ("math", "∀∑∫"), ("emoji", "😀🔒")];

/// Number of characters of a sample.
const SAMPLE_LENGTH: usize = 12;
const MIN_SAMPLE_LENGTH: usize = 4;

/// Code points after the first typical character in which the sample is searched.
const SAMPLE_BLOCK: u32 = 0x100;

/// The kind of symbol and icon fonts and of those with one of [`KINDS`].
const SYMBOLS: &str = "symbols";

/// The names of the scripts and kinds of characters in [`FontDetails::characters`].
pub fn character_properties() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let names = CHARACTERS.iter().chain(KINDS).map(|(name, _)| *name);
        names.chain([SYMBOLS]).collect()
    })
}

/// The group of a font by its look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum FontGroup {
    /// Looks like written by hand.
    Handwriting,
    /// For titles and ornaments.
    Decorative,
    /// The file does not say it.
    #[default]
    Unknown,
    /// With serifs.
    Serif,
    /// Without serifs.
    Sans,
    /// Symbols and icons instead of letters.
    Dingbats,
}

impl FontGroup {
    /// All groups in their order in a picture.
    pub const ALL: [Self; 6] = [
        Self::Handwriting,
        Self::Decorative,
        Self::Unknown,
        Self::Serif,
        Self::Sans,
        Self::Dingbats,
    ];

    /// The name in the list.
    pub fn name(self) -> &'static str {
        match self {
            Self::Handwriting => "handwriting",
            Self::Decorative => "decorative",
            Self::Unknown => "unknown",
            Self::Serif => "serif",
            Self::Sans => "sans",
            Self::Dingbats => "dingbats",
        }
    }
}

/// What is known about a font that `--font` chooses by a name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontDetails {
    /// Whether all characters have the same width; `None` without Latin letters.
    pub monospaced: Option<bool>,
    /// The group.
    pub group: FontGroup,
    /// The names of the weights, from light to heavy.
    pub weights: Vec<&'static str>,
    /// Whether there is an italic or oblique face.
    pub italic: bool,
    /// Scripts and kinds of characters.
    pub characters: Vec<&'static str>,
    /// The font file; `None` for an embedded font.
    pub path: Option<PathBuf>,
    /// The characters it has.
    pub coverage: Coverage,
}

/// The characters of a font as ranges of code points, in ascending order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage(Vec<(u32, u32)>);

impl Coverage {
    fn read(font: &FontRef<'_>) -> Self {
        let mut codes: Vec<u32> = font.charmap().mappings().map(|(code, _)| code).collect();
        codes.sort_unstable();
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        for code in codes {
            match ranges.last_mut() {
                Some((_, last)) if code <= *last + 1 => *last = code,
                _ => ranges.push((code, code)),
            }
        }
        Self(ranges)
    }

    fn has(&self, character: char) -> bool {
        let code = u32::from(character);
        let after = self.0.partition_point(|&(first, _)| first <= code);
        after > 0 && self.0[after - 1].1 >= code
    }
}

impl FontDetails {
    /// Some characters of the font for one of its [`FontDetails::characters`], e.g. the start of
    /// the alphabet; `None` if it has hardly any.
    pub fn sample(&self, property: &str) -> Option<String> {
        if !self.characters.contains(&property) {
            return None;
        }
        let codes = self
            .coverage
            .0
            .iter()
            .flat_map(|&(first, last)| first..=last);
        let sample: String = if property == SYMBOLS {
            codes
                .filter(|&code| is_symbol(code))
                .filter_map(char::from_u32)
                .take(SAMPLE_LENGTH)
                .collect()
        } else {
            let mut table = CHARACTERS.iter().chain(KINDS);
            let first = table
                .find(|(name, _)| *name == property)?
                .1
                .chars()
                .next()?;
            let block = u32::from(first)..u32::from(first) + SAMPLE_BLOCK;
            codes
                .filter(|code| block.contains(code))
                .filter_map(char::from_u32)
                .filter(|c| c.is_alphabetic() == first.is_alphabetic())
                .take(SAMPLE_LENGTH)
                .collect()
        };
        (sample.chars().count() >= MIN_SAMPLE_LENGTH).then_some(sample)
    }

    /// Whether the font has this character.
    pub fn has(&self, character: char) -> bool {
        self.coverage.has(character)
    }

    /// Reads widths, group and characters of a face; weights and path are left empty.
    pub(crate) fn read(bytes: &[u8], index: u32) -> Self {
        let mut details = Self::default();
        if let Ok(font) = FontRef::from_index(bytes, index) {
            let symbols_only = has_only_symbols(&font);
            details.monospaced = monospaced(&font);
            details.group = if symbols_only {
                FontGroup::Dingbats
            } else {
                classified(&font)
            };
            details.characters = characters(&font, symbols_only);
            details.coverage = Coverage::read(&font);
        }
        details
    }
}

fn has_all(font: &FontRef<'_>, characters: &str) -> bool {
    let charmap = font.charmap();
    characters.chars().all(|c| charmap.map(c).is_some())
}

/// Compares a narrow with a wide letter: many files lack the mark for a fixed width (Q-235).
fn monospaced(font: &FontRef<'_>) -> Option<bool> {
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let width = |c: char| metrics.advance_width(charmap.map(c)?);
    let (narrow, wide, dot) = (width('i')?, width('M')?, width('.')?);
    let same = |a: f32, b: f32| (a - b).abs() < 0.5;
    Some(same(narrow, wide) && same(narrow, dot))
}

/// The group from the table `OS/2`: PANOSE, then the family class.
fn classified(font: &FontRef<'_>) -> FontGroup {
    let Ok(os2) = font.os2() else {
        return FontGroup::Unknown;
    };
    let panose = os2.panose_10();
    let kind = panose.first().copied().unwrap_or(0);
    let serifs = panose.get(1).copied().unwrap_or(0);
    let class = os2.s_family_class() >> 8;
    match (kind, class) {
        (3, _) | (_, 10) => FontGroup::Handwriting,
        (4, _) | (_, 9) => FontGroup::Decorative,
        (2, _) if (2..=10).contains(&serifs) => FontGroup::Serif,
        (2, _) if serifs >= 11 => FontGroup::Sans,
        (_, 1..=5 | 7) => FontGroup::Serif,
        (_, 8) => FontGroup::Sans,
        (5, _) | (_, 12) => FontGroup::Dingbats,
        _ => FontGroup::Unknown,
    }
}

/// Whether the font has symbols or private characters (icons), but hardly any letters, of
/// whatever script.
fn has_only_symbols(font: &FontRef<'_>) -> bool {
    // Braille patterns are in fonts for symbols too
    let mut scripts = CHARACTERS.iter().filter(|(name, _)| *name != "braille");
    if scripts.any(|(_, letters)| has_all(font, letters)) {
        return false;
    }
    let (mut symbols, mut letters) = (0_u32, 0_u32);
    for (code, _) in font.charmap().mappings() {
        if is_symbol(code) {
            symbols += 1;
        } else if char::from_u32(code).is_some_and(char::is_alphabetic) {
            letters += 1;
        }
    }
    symbols > letters
}

/// Whether the character is a symbol or in a private area; not the dotted circle, which carries the
/// marks of many scripts.
fn is_symbol(code: u32) -> bool {
    code != 0x25CC
        && matches!(
            code,
            0x2100..=0x2BFF
                | 0xE000..=0xF8FF
                | 0x1_CF00..=0x1_CFCF
                | 0x1_D000..=0x1_D24F
                | 0x1_F000..=0x1_FBFF
                | 0xF_0000..=0x10_FFFD
        )
}

fn characters(font: &FontRef<'_>, symbols_only: bool) -> Vec<&'static str> {
    let of = |table: &'static [(&'static str, &'static str)]| {
        let found = table.iter().filter(|(_, typical)| has_all(font, typical));
        found.map(|(name, _)| *name)
    };
    let mut names: Vec<&str> = of(CHARACTERS).collect();
    let scripts = names.len();
    names.extend(of(KINDS));
    if symbols_only || names.len() > scripts {
        names.push(SYMBOLS);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str) -> FontDetails {
        let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts");
        FontDetails::read(&std::fs::read(format!("{fonts}/{file}.ttf")).unwrap(), 0)
    }

    #[test]
    fn fr_ext_13_details_of_text_fonts() {
        let roboto = read("Roboto-Regular");
        assert_eq!(roboto.monospaced, Some(false));
        assert!(
            roboto
                .characters
                .starts_with(&["latin", "greek", "cyrillic"])
        );
        assert_eq!(read("RobotoMono-Regular").monospaced, Some(true));
        // bold and italic belong to the same group
        assert_eq!(read("Roboto-BoldItalic").group, roboto.group);
    }

    #[test]
    fn fr_ext_13_symbol_fonts_are_dingbats() {
        for file in ["NotoSansSymbols2-Regular", "NotoEmoji"] {
            let details = read(file);
            assert_eq!(details.group, FontGroup::Dingbats, "{file}");
            assert!(details.characters.contains(&SYMBOLS), "{details:?}");
            assert!(!details.characters.contains(&"latin"), "{details:?}");
        }
        let math = read("NotoSansMath-Regular").characters;
        assert!(
            math.contains(&"math") && math.contains(&SYMBOLS),
            "{math:?}"
        );
    }

    #[test]
    fn fr_ext_13_coverage() {
        let roboto = read("Roboto-Regular");
        assert!("Aaz 9ÄÖÜßΩЖ".chars().all(|c| roboto.has(c)));
        assert!(!"→ก🔋\u{1}\u{10ffff}".chars().any(|c| roboto.has(c)));
        assert!(read("NotoEmoji").has('🔋'));
    }

    #[test]
    fn fr_ext_15_sample_of_own_characters() {
        let roboto = read("Roboto-Regular");
        assert_eq!(roboto.sample("greek").unwrap(), "ΑΒΓΔΕΖΗΘΙΚΛΜ");
        assert_eq!(roboto.sample("cyrillic").unwrap(), "АБВГДЕЖЗИЙКЛ");
        assert_eq!(roboto.sample("thai"), None);
        assert_eq!(roboto.sample("no property"), None);
        let symbols = read("NotoSansSymbols2-Regular").sample("symbols").unwrap();
        assert_eq!(symbols.chars().count(), 12);
        assert!(read("NotoEmoji").sample("emoji").unwrap().starts_with('😀'));
    }

    #[test]
    fn fr_ext_13_unreadable_file() {
        let details = FontDetails::read(b"no font", 0);
        assert_eq!(
            (details.monospaced, details.group),
            (None, FontGroup::Unknown)
        );
        assert_eq!(details.characters, [""; 0]);
    }
}
