// SPDX-License-Identifier: GPL-3.0-only
//! Values that stand in a text as they are, whatever Markdown, formulas or `\u` make of their
//! characters (FR-EXT-08, FR-EXT-09): while the text is parsed they consist of noncharacters
//! (U+FDD0–U+FDEF), which no parser knows as a marker and no font has.

/// Stands before a value, so that an empty one is not nothing: `**{x}**` stays bold text.
const START: char = '\u{fdef}';

/// The first of 16 characters for hexadecimal digits.
const DIGIT: u32 = 0xfdd0;

/// Digits per character.
const DIGITS: usize = 6;

/// `value` as a literal for the lines of a [`crate::TextBlock`] with `-m` or `--latex`; it counts
/// as a word there. [`plain`] turns it back.
///
/// ```
/// use pt_print_render::{literal, plain};
///
/// let text = format!("*{}*", literal("a*b"));
/// assert!(!text.contains("a*b"));
/// assert_eq!(plain(&text), "*a*b*");
/// ```
pub fn literal(value: &str) -> String {
    let digits = value.chars().flat_map(|c| {
        (0..DIGITS)
            .rev()
            .filter_map(move |place| char::from_u32(DIGIT + (u32::from(c) >> (4 * place) & 0xf)))
    });
    std::iter::once(START).chain(digits).collect()
}

/// Whether `c` belongs to a [`literal`].
pub(crate) fn is_literal(c: char) -> bool {
    c == START || digit(c).is_some()
}

fn digit(c: char) -> Option<u32> {
    u32::from(c).checked_sub(DIGIT).filter(|digit| *digit < 16)
}

/// `text` with the values of its literals.
pub fn plain(text: &str) -> String {
    if !text.contains(START) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c != START {
            out.push(c);
            continue;
        }
        while let Some((character, length)) = character(rest) {
            out.push(character);
            rest = &rest[length..];
        }
    }
    out
}

/// The character that the digits at the start of `text` stand for and their length in bytes.
fn character(text: &str) -> Option<(char, usize)> {
    let mut chars = text.chars();
    let (mut point, mut length) = (0, 0);
    for _ in 0..DIGITS {
        let c = chars.next()?;
        point = point << 4 | digit(c)?;
        length += c.len_utf8();
    }
    Some((char::from_u32(point)?, length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{Section, Style, parse_line};
    use proptest::prelude::*;

    #[test]
    fn fr_ext_09_literal_is_a_word() {
        // as `a_b_c`: no emphasis inside of a word
        let value = literal("*");
        let text = format!("{value}_{value}_{value}");
        let expected = Section::Text {
            text: text.clone(),
            style: Style::PLAIN,
        };
        assert_eq!(parse_line(&text), [expected]);
    }

    #[test]
    fn fr_ext_09_literal_and_back() {
        assert_eq!(plain(&literal("")), "");
        proptest!(|(a in "\\PC{0,8}", b in "\\PC{0,8}")| {
            prop_assert_eq!(plain(&format!("x{}{}*", literal(&a), literal(&b))), format!("x{a}{b}*"));
        });
        proptest!(|(text in "[\u{fdd0}-\u{fdef}a]{0,20}")| {
            let _ = plain(&text);
        });
    }
}
