// SPDX-License-Identifier: GPL-3.0-only
//! Rules for `--list-symbols` (FR-INF-03), and for the pictures of `--list-symbols` and
//! `--list-fonts` with `--preview` (FR-EXT-15).

use pt_print_render::{
    Bitmap, FontSize, OverviewError, Symbol, SymbolGroup, find_symbols, symbol_group_overview,
    symbol_groups, symbol_overview, unescape_unicode,
};

use crate::ValidationError;

/// What `--list-symbols` shows (FR-INF-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolList {
    /// The groups with their number of symbols.
    Groups(&'static [SymbolGroup]),
    /// The symbols found, may be empty.
    Symbols(Vec<Symbol>),
}

/// The symbols for `words`; without a word the groups, or `all` symbols (`--force`), in the order
/// of the overview (FR-INF-03, Q-235).
pub fn list_symbols(words: &str, all: bool) -> SymbolList {
    let groups = symbol_groups();
    if !words.trim().is_empty() {
        SymbolList::Symbols(find_symbols(words))
    } else if all {
        let symbols = groups.iter().flat_map(|group| &group.symbols);
        SymbolList::Symbols(symbols.copied().collect())
    } else {
        SymbolList::Groups(groups)
    }
}

/// Sample of the picture of `--list-fonts` without `-t` for fonts with Latin letters (Q-231 (9)).
pub const FONT_SAMPLE: &str = "Example text Aa Bb 1234567890";

/// The sample for the picture of `--list-fonts`: the only one of `texts` (`-t`) with `\u` replaced
/// (FR-TXT-01b), `None` without `-t`.
///
/// ```
/// use pt_print_core::font_sample;
///
/// assert_eq!(font_sample(&[], false).unwrap(), None);
/// assert_eq!(font_sample(&[r"10 k\u03a9"], false).unwrap().unwrap(), "10 kΩ");
/// ```
///
/// # Errors
/// V50 for several texts, `-n` (`newline`), a line break or an empty text, V49 for an invalid
/// `\u`.
pub fn font_sample(texts: &[&str], newline: bool) -> Result<Option<String>, ValidationError> {
    match texts {
        [] if !newline => Ok(None),
        [text]
            if !newline
                && !text.trim().is_empty()
                && !text.contains(['\n', '\r'])
                && !text.contains("\\n") =>
        {
            Ok(Some(unescape_unicode(text, false, false)?))
        }
        _ => Err(ValidationError::FontSample),
    }
}

/// The picture of the symbols of [`list_symbols`] in `size`: `found` for `words`, without a word
/// all symbols by group (FR-EXT-15).
///
/// # Errors
/// [`OverviewError`] if there are too many symbols or the picture gets too large.
pub fn symbol_picture(
    words: &str,
    found: &[Symbol],
    size: FontSize,
) -> Result<Bitmap, OverviewError> {
    if words.trim().is_empty() {
        symbol_group_overview(symbol_groups(), size)
    } else {
        symbol_overview(found, size)
    }
}

/// V51: the picture of `--list-symbols` needs a word, a group or `all` symbols (`--force`);
/// otherwise only the groups are listed.
///
/// # Errors
/// [`ValidationError::PictureWithoutWord`] if `words` is empty and not `all`.
pub fn check_symbol_picture(words: &str, all: bool) -> Result<(), ValidationError> {
    if words.trim().is_empty() && !all {
        return Err(ValidationError::PictureWithoutWord);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_inf_03_groups_or_symbols() {
        for all in [false, true] {
            let SymbolList::Symbols(found) = list_symbols("battery", all) else {
                panic!("groups for a word");
            };
            assert_eq!(found.len(), 2);
        }
        let SymbolList::Groups(groups) = list_symbols(" ", false) else {
            panic!("symbols without a word");
        };
        let SymbolList::Symbols(all) = list_symbols("", true) else {
            panic!("groups with --force");
        };
        let number: usize = groups.iter().map(|g| g.symbols.len()).sum();
        assert_eq!(all.len(), number);
        assert_eq!(all[0], groups[0].symbols[0]);
    }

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
        assert!(check_symbol_picture("lock", false).is_ok());
        assert!(check_symbol_picture("", true).is_ok());
        assert_eq!(check_symbol_picture(" ", false).unwrap_err().id(), "V51");
    }
}
