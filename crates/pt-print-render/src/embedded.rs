// SPDX-License-Identifier: GPL-3.0-only
//! Roboto, Roboto Mono and the Noto fonts for symbols and emoji, embedded in the program
//! (FR-PLT-03, Q-34, Q-213, Q-215): the files of `tests/fonts` (OFL-1.1, licenses there), compressed by
//! `build.rs` (Q-189, ADR 0021, ADR 0022). Only the face that is needed is decompressed.

use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;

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
