// SPDX-License-Identifier: GPL-3.0-only
//! Roboto, Roboto Mono and the Noto fonts for symbols and emoji, embedded in the program
//! (FR-PLT-03, Q-34, Q-213, Q-215): the files of `tests/fonts` (OFL-1.1, licenses there), compressed by
//! `build.rs` (Q-189, ADR 0021, ADR 0022). Only the face that is needed is decompressed.

use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

use crate::font::FontData;
use crate::text::Face;

/// Heaviest weight for which the regular face is chosen, as in the font matching of CSS with the
/// weights 400 and 700.
const LAST_REGULAR_WEIGHT: u16 = 500;

macro_rules! face {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".ttf.zz"))
    };
}

/// The faces of a family: regular, bold, italic, bold italic.
type Family = [&'static [u8]; 4];

const ROBOTO: Family = [
    face!("Roboto-Regular"),
    face!("Roboto-Bold"),
    face!("Roboto-Italic"),
    face!("Roboto-BoldItalic"),
];

const ROBOTO_MONO: Family = [
    face!("RobotoMono-Regular"),
    face!("RobotoMono-Bold"),
    face!("RobotoMono-Italic"),
    face!("RobotoMono-BoldItalic"),
];

/// The families of [`font`], as they are chosen by name.
pub(crate) const FAMILIES: [&str; 3] = ["Noto Emoji", "Roboto", "Roboto Mono"];

/// The font file of the embedded `family` (lower case, without spaces) that matches best; `None`
/// for any other family. Noto Emoji has its weights in one file; it is needed although it is
/// always embedded for missing characters, as fontconfig may hide an installed one behind Noto
/// Color Emoji.
pub(crate) fn font(family: &str, weight: u16, italic: bool) -> Option<Vec<u8>> {
    let [regular, bold, regular_italic, bold_italic] = match family {
        "roboto" => ROBOTO,
        "robotomono" => ROBOTO_MONO,
        "notoemoji" => return decompress(EMOJI),
        _ => return None,
    };
    let compressed = match (weight > LAST_REGULAR_WEIGHT, italic) {
        (false, false) => regular,
        (true, false) => bold,
        (false, true) => regular_italic,
        (true, true) => bold_italic,
    };
    decompress(compressed)
}

fn decompress(compressed: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    ZlibDecoder::new(compressed).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The fonts for symbols in the order in which they are searched: the arrows of Noto Sans Math are
/// larger and heavier than those of Noto Sans Symbols and include `⇄` and `↻`.
const SYMBOLS: [&[u8]; 3] = [
    face!("NotoSansSymbols2-Regular"),
    face!("NotoSansMath-Regular"),
    face!("NotoSansSymbols-Regular"),
];

/// Noto Emoji, a variable font set in the weight 400 (Q-215).
const EMOJI: &[u8] = face!("NotoEmoji");

/// The Unicode version of the built-in symbols (FR-INF-03), from `data/symbols.tsv`.
pub const UNICODE_VERSION: &str = env!("PT_PRINT_UNICODE_VERSION");

/// An embedded font family and its version, for `--version -v` (FR-EXT-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedFont {
    /// Family name, e.g. `Roboto`.
    pub family: String,
    /// Version of the font file, e.g. `3.016`.
    pub version: String,
}

/// The embedded font families with their versions, from the name table of one face each: Roboto,
/// Roboto Mono, the fonts for symbols in the order they are searched, Noto Emoji and the `KaTeX`
/// fonts of formulas (FR-PLT-03, FR-TEX-03).
pub fn embedded_fonts() -> Vec<EmbeddedFont> {
    let embedded = [
        ROBOTO[0],
        ROBOTO_MONO[0],
        SYMBOLS[0],
        SYMBOLS[1],
        SYMBOLS[2],
        EMOJI,
    ];
    let mut files: Vec<std::sync::Arc<[u8]>> = embedded
        .iter()
        .filter_map(|compressed| decompress(compressed))
        .map(Into::into)
        .collect();
    files.extend(crate::math::katex_main_font());
    files.iter().filter_map(|bytes| describe(bytes)).collect()
}

/// Family and version of a font file; `Version 3.016; 2023` and `Version 2.008` give `3.016` and
/// `2.008`.
fn describe(bytes: &[u8]) -> Option<EmbeddedFont> {
    let face = FontRef::new(bytes).ok()?;
    let name = |id: StringId| {
        face.localized_strings(id)
            .english_or_first()
            .map(|name| name.chars().collect::<String>())
    };
    let family = name(StringId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| name(StringId::FAMILY_NAME))?;
    // the KaTeX fonts are named `KaTeX_Main`, `KaTeX_Math`, …
    let family = if family.starts_with("KaTeX_") {
        "KaTeX".to_owned()
    } else {
        family
    };
    let version = name(StringId::VERSION_STRING)?;
    let version = version.trim_start_matches("Version").trim();
    let version = version.split([';', ' ']).next().unwrap_or(version);
    Some(EmbeddedFont {
        family,
        version: version.to_owned(),
    })
}

type LazyFace = OnceLock<Option<Face>>;

/// The face of an embedded font, decompressed on first use.
fn lazy(face: &'static LazyFace, compressed: &[u8]) -> Option<&'static Face> {
    face.get_or_init(|| {
        Face::new(FontData {
            bytes: decompress(compressed)?.into(),
            index: 0,
            path: None,
            weight: 400,
            closest_in: None,
        })
    })
    .as_ref()
}

/// The first embedded font for symbols that has `character` (FR-TXT-03, Q-213).
pub(crate) fn symbol_face(character: char) -> Option<&'static Face> {
    static FACES: [LazyFace; 3] = [const { OnceLock::new() }; 3];
    SYMBOLS.iter().zip(&FACES).find_map(|(compressed, face)| {
        lazy(face, compressed).filter(|face| face.glyph_id(character).is_some())
    })
}

/// The embedded font for emoji (FR-TXT-03, Q-215).
pub(crate) fn emoji_face() -> Option<&'static Face> {
    static FACE: LazyFace = OnceLock::new();
    lazy(&FACE, EMOJI)
}

/// The embedded Roboto for characters missing in Roboto Mono (FR-TXT-03, Q-217).
pub(crate) fn roboto_face(style: RobotoStyle) -> Option<&'static Face> {
    static FACES: [LazyFace; 4] = [const { OnceLock::new() }; 4];
    let index = usize::from(style.bold) + 2 * usize::from(style.italic);
    lazy(&FACES[index], ROBOTO[index])
}

/// A face of [`ROBOTO`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RobotoStyle {
    bold: bool,
    italic: bool,
}

impl RobotoStyle {
    pub(crate) fn new(weight: f32, italic: bool) -> Self {
        Self {
            bold: weight > f32::from(LAST_REGULAR_WEIGHT),
            italic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-EXT-19: the families with the versions of their files (`tests/fonts/README.md`).
    #[test]
    fn fr_ext_19_embedded_fonts() {
        let fonts: Vec<String> = embedded_fonts()
            .iter()
            .map(|font| format!("{} {}", font.family, font.version))
            .collect();
        assert_eq!(
            fonts[..6],
            [
                "Roboto 3.016",
                "Roboto Mono 3.001",
                "Noto Sans Symbols 2 2.008",
                "Noto Sans Math 3.000",
                "Noto Sans Symbols 2.003",
                "Noto Emoji 3.002",
            ]
        );
        assert_eq!(fonts.len(), 7);
        assert!(fonts[6].starts_with("KaTeX "), "{fonts:?}");
    }

    /// FR-EXT-19: the version of the header of `data/symbols.tsv`.
    #[test]
    fn fr_ext_19_unicode_version() {
        let header = include_str!("../../../data/symbols.tsv");
        assert!(
            header.contains(&format!("from Unicode {UNICODE_VERSION} and")),
            "{UNICODE_VERSION}"
        );
    }
}
