// SPDX-License-Identifier: GPL-3.0-only
//! `\u` in the texts of the command line: the character with this code point (FR-TXT-01b, Q-211).

use crate::literal::literal;
use crate::markdown::{code_span_length, image_length};
use crate::math::formula_length;

/// `\u` with a value that is no character for a label (V49), as given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid character '{0}'")]
pub struct InvalidCharacter(pub String);

/// `line` with `\uHHHH` and `\u{H…}` replaced by their characters, except in code spans and
/// images (with `markdown`) and in formulas (with `latex`). The characters are always text: one
/// that Markdown or the formulas would read as a marker gets a backslash. The result is not
/// evaluated again.
///
/// # Errors
/// [`InvalidCharacter`] for surrogates, values above 10FFFF and control characters.
///
/// ```
/// use pt_print_render::unescape_unicode;
///
/// assert_eq!(unescape_unicode(r"A \u2192 \u{42}", false, false).unwrap(), "A → B");
/// assert_eq!(unescape_unicode(r"C:\users", false, false).unwrap(), r"C:\users");
/// ```
pub fn unescape_unicode(
    line: &str,
    markdown: bool,
    latex: bool,
) -> Result<String, InvalidCharacter> {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if let Some((digits, length)) = unicode_escape(rest) {
            let character = u32::from_str_radix(digits, 16)
                .ok()
                .and_then(char::from_u32)
                .filter(|c| !c.is_control())
                .ok_or_else(|| InvalidCharacter(rest[..length].to_owned()))?;
            if latex && !markdown && character == '\\' {
                // without Markdown a backslash cannot be escaped, but it would escape a `$`
                out.push_str(&literal("\\"));
            } else {
                if (markdown && character.is_ascii_punctuation()) || (latex && character == '$') {
                    out.push('\\');
                }
                out.push(character);
            }
            rest = &rest[length..];
            continue;
        }
        let length = match special_part(rest, markdown, latex) {
            Some((_, length)) => length,
            None if markdown && c == '!' => image_length(rest).unwrap_or(1),
            None => c.len_utf8(),
        };
        out.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    Ok(out)
}

/// The notation of `character` that [`unescape_unicode`] reads (FR-TXT-01b).
///
/// ```
/// use pt_print_render::escape_unicode;
///
/// assert_eq!(escape_unicode('✓'), r"\u2713");
/// assert_eq!(escape_unicode('🔋'), r"\u{1F50B}");
/// ```
pub fn escape_unicode(character: char) -> String {
    match u32::from(character) {
        point @ ..=0xffff => format!("\\u{point:04X}"),
        point => format!("\\u{{{point:X}}}"),
    }
}

/// A part of a text in which braces are no placeholders (FR-EXT-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    /// A formula, a `\u{…}` or a character behind a backslash that has no meaning there.
    Verbatim,
    /// A code span: neither formulas nor backslashes have a meaning in it.
    Code,
}

/// The special part at the start of `text` and its length, with the same rules as
/// [`unescape_unicode`]; `None` if the first character is plain text.
///
/// ```
/// use pt_print_render::{Special, special_part};
///
/// assert_eq!(special_part(r"\u{2192} {n}", false, false), Some((Special::Verbatim, 8)));
/// assert_eq!(special_part("$x_{n}$", false, true), Some((Special::Verbatim, 7)));
/// assert_eq!(special_part("`{n}`", true, false), Some((Special::Code, 5)));
/// assert_eq!(special_part("{n}", true, true), None);
/// ```
pub fn special_part(text: &str, markdown: bool, latex: bool) -> Option<(Special, usize)> {
    if let Some((_, length)) = unicode_escape(text) {
        return Some((Special::Verbatim, length));
    }
    match text.chars().next()? {
        '`' if markdown => {
            let run = text.len() - text.trim_start_matches('`').len();
            Some((Special::Code, code_span_length(text).unwrap_or(run)))
        }
        '$' if latex => formula_length(text).map(|length| (Special::Verbatim, length)),
        '\\' => {
            let next = text[1..].chars().next()?;
            // an escaped marker opens nothing
            let escapes = markdown && next.is_ascii_punctuation() || latex && next == '$';
            // a `\u` behind a backslash is still replaced
            (escapes && unicode_escape(&text[1..]).is_none()).then_some((Special::Verbatim, 2))
        }
        _ => None,
    }
}

/// The hexadecimal digits of the `\uHHHH` or `\u{H…}` (1 to 6 digits) at the start of `text` and
/// its length; `None` if it is text.
fn unicode_escape(text: &str) -> Option<(&str, usize)> {
    let rest = text.strip_prefix("\\u")?;
    let (digits, length) = match rest.strip_prefix('{') {
        Some(braced) => {
            let digits = braced.split_once('}')?.0;
            (digits, digits.len() + r"\u{}".len())
        }
        None => (rest.get(..4)?, r"\u0000".len()),
    };
    if !(1..=6).contains(&digits.len()) {
        return None;
    }
    digits
        .bytes()
        .all(|b| b.is_ascii_hexdigit())
        .then_some((digits, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(line: &str) -> String {
        unescape_unicode(line, false, false).unwrap()
    }

    #[test]
    fn q_211_notation() {
        for (line, result) in [
            (r"\u2192", "→"),
            (r"a\u{1F512}b", "a🔒b"),
            (r"\u00B5\u00b5", "µµ"),
            (r"\u{a}x".replace('a', "b5").as_str(), "µx"),
            // exactly four digits
            (r"\u21925", "→5"),
            // text
            (r"C:\users", r"C:\users"),
            (r"\u20", r"\u20"),
            (r"\u{}", r"\u{}"),
            (r"\u{1234567}", r"\u{1234567}"),
            (r"\u{12", r"\u{12"),
            (r"\u{+1}", r"\u{+1}"),
            (r"\u12é4", r"\u12é4"),
            (r"\U2192 \x41", r"\U2192 \x41"),
            // not evaluated again
            (r"\u{5c}u2192", r"\u2192"),
            (r"\\u2192", r"\→"),
        ] {
            assert_eq!(plain(line), result, "{line:?}");
        }
    }

    #[test]
    fn q_211_invalid_characters() {
        for line in [
            r"\ud800",
            r"\uDFFF",
            r"\u{110000}",
            r"\u000a",
            r"\u{9}",
            r"\u0085",
        ] {
            let error = unescape_unicode(&format!("a{line}b"), false, false).unwrap_err();
            assert_eq!(error.to_string(), format!("invalid character '{line}'"));
        }
    }

    #[test]
    fn q_211_always_text() {
        let markdown = |line| unescape_unicode(line, true, false).unwrap();
        assert_eq!(markdown(r"\u002aa\u002a *b*"), r"\*a\* *b*");
        assert_eq!(markdown(r"`\u2192` \u2192"), r"`\u2192` →");
        assert_eq!(markdown(r"\`\u2192` "), r"\`→` ");
        assert_eq!(markdown(r"![](a\u2192.png)\u2192"), r"![](a\u2192.png)→");
        assert_eq!(markdown(r"\u{5c}u2192"), r"\\u2192");
        // without -m neither markers nor code spans
        assert_eq!(plain(r"\u002a`\u2192`"), "*`→`");
        let latex = |line| unescape_unicode(line, false, true).unwrap();
        assert_eq!(latex(r"\u0024x$ $\u2192$ \u2192"), r"\$x$ $\u2192$ →");
        assert_eq!(latex(r"\$\u2192$"), r"\$→$");
        // a backslash before a formula stays a backslash and does not escape the `$`
        let backslash = latex(r"\u005c$x$");
        assert_eq!(crate::plain(&backslash), r"\$x$");
        let sections = crate::math::parse_plain(&backslash);
        assert_eq!(sections.len(), 2, "{sections:?}");
    }

    #[test]
    fn q_211_other_text_unchanged() {
        use proptest::prelude::*;
        proptest!(|(line in r"[a-f0-9u{}`*!\[\]()\\$ é]{0,16}", markdown: bool, latex: bool)| {
            let result = unescape_unicode(&line, markdown, latex);
            if !line.contains("\\u") {
                prop_assert_eq!(result, Ok(line));
            }
        });
    }
}
