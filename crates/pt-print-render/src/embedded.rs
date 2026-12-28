// SPDX-License-Identifier: GPL-3.0-only
//! Roboto and Roboto Mono, embedded in the program (FR-PLT-03, Q-34): the files of `tests/fonts`
//! (Apache-2.0 and OFL-1.1, licenses there), compressed by `build.rs` (Q-189, ADR 0021). Only the
//! face that is needed is decompressed.

use std::io::Read;

use flate2::read::ZlibDecoder;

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

/// The font file of the embedded `family` (lower case, without spaces) that matches best; `None`
/// for any other family.
pub(crate) fn font(family: &str, weight: u16, italic: bool) -> Option<Vec<u8>> {
    let [regular, bold, regular_italic, bold_italic] = match family {
        "roboto" => ROBOTO,
        "robotomono" => ROBOTO_MONO,
        _ => return None,
    };
    let compressed = match (weight > LAST_REGULAR_WEIGHT, italic) {
        (false, false) => regular,
        (true, false) => bold,
        (false, true) => regular_italic,
        (true, true) => bold_italic,
    };
    let mut bytes = Vec::new();
    ZlibDecoder::new(compressed).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}
