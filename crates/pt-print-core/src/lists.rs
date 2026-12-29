// SPDX-License-Identifier: GPL-3.0-only
//! Rules for the pictures of `--list-symbols` and `--list-fonts` with `--preview` (FR-EXT-15).

use pt_print_render::unescape_unicode;

use crate::ValidationError;

/// Sample of the picture of `--list-fonts` without `-t` (Q-231 (9)).
pub const FONT_SAMPLE: &str = "Example text Aa Bb 1234567890";

/// The sample for the picture of `--list-fonts`: the only one of `texts` (`-t`) with `\u` replaced
/// (FR-TXT-01b), without `-t` [`FONT_SAMPLE`].
///
/// ```
/// use pt_print_core::{FONT_SAMPLE, font_sample};
///
/// assert_eq!(font_sample(&[], false).unwrap(), FONT_SAMPLE);
/// assert_eq!(font_sample(&[r"10 k\u03a9"], false).unwrap(), "10 kΩ");
/// ```
///
/// # Errors
/// V50 for several texts, `-n` (`newline`), a line break or an empty text, V49 for an invalid
/// `\u`.
pub fn font_sample(texts: &[&str], newline: bool) -> Result<String, ValidationError> {
    match texts {
        [] if !newline => Ok(FONT_SAMPLE.to_owned()),
        [text]
            if !newline
                && !text.trim().is_empty()
                && !text.contains(['\n', '\r'])
                && !text.contains("\\n") =>
        {
            Ok(unescape_unicode(text, false, false)?)
        }
        _ => Err(ValidationError::FontSample),
    }
}

/// V51: the picture of `--list-symbols` needs a word or a group; without it only the groups are
/// listed.
///
/// # Errors
/// [`ValidationError::PictureWithoutWord`] if `words` is empty.
pub fn check_symbol_picture(words: &str) -> Result<(), ValidationError> {
    if words.trim().is_empty() {
        return Err(ValidationError::PictureWithoutWord);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v50_font_sample_is_one_line() {
        for (texts, newline) in [
            (&["a", "b"][..], false),
            (&["a"], true),
            (&[], true),
            (&["a\nb"], false),
            (&[r"a\nb"], false),
            (&[" "], false),
        ] {
            let error = font_sample(texts, newline).unwrap_err();
            assert_eq!(error.id(), "V50", "{texts:?}");
        }
        let error = font_sample(&[r"\ud800"], false).unwrap_err();
        assert_eq!(error.id(), "V49");
    }

    #[test]
    fn v51_symbol_picture_needs_a_word() {
        assert!(check_symbol_picture("lock").is_ok());
        assert_eq!(check_symbol_picture(" ").unwrap_err().id(), "V51");
    }
}
