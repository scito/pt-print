// SPDX-License-Identifier: GPL-3.0-only
//! `--symbol-fonts`: the fonts for characters the font of a text lacks (FR-TXT-03, Q-218).

/// The word for the embedded fonts.
const AUTO: &str = "auto";

/// An entry of `--symbol-fonts`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum SymbolFont {
    /// `auto`: the embedded fonts, also Roboto for Roboto Mono (Q-217).
    Embedded,
    /// A name with styles or a file, as `--font`.
    Font(String),
}

/// The value of `--symbol-fonts`: at least one font, searched in this order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SymbolFonts(Vec<SymbolFont>);

impl Default for SymbolFonts {
    /// `auto`.
    fn default() -> Self {
        Self(vec![SymbolFont::Embedded])
    }
}

impl SymbolFonts {
    /// Parses fonts separated by commas; `None` if one is empty or `auto` has a style.
    ///
    /// ```
    /// use pt_print_render::SymbolFonts;
    ///
    /// assert_eq!(SymbolFonts::parse("auto"), Some(SymbolFonts::default()));
    /// assert_eq!(
    ///     SymbolFonts::parse("Segoe UI Emoji, auto"),
    ///     SymbolFonts::from_list(["Segoe UI Emoji", "auto"])
    /// );
    /// assert_eq!(SymbolFonts::parse("Segoe UI Emoji,"), None);
    /// ```
    pub fn parse(value: &str) -> Option<Self> {
        Self::from_list(value.split(','))
    }

    /// The fonts of a list, whose names may have commas; `None` if it or one of them is empty.
    pub fn from_list<'a>(fonts: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let fonts: Option<Vec<SymbolFont>> = fonts
            .into_iter()
            .map(|font| match font.trim() {
                "" => None,
                // `auto` stands for several fonts, so it has no styles
                font if font.starts_with("auto:") => None,
                AUTO => Some(SymbolFont::Embedded),
                font => Some(SymbolFont::Font(font.to_owned())),
            })
            .collect();
        fonts.filter(|fonts| !fonts.is_empty()).map(Self)
    }

    pub(crate) fn entries(&self) -> &[SymbolFont] {
        &self.0
    }
}
