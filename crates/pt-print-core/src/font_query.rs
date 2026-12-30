// SPDX-License-Identifier: GPL-3.0-only
//! The words of `--list-fonts`: parts of the name and filters such as `:mono` or `:thai,lao`
//! (FR-EXT-13, Q-235, Q-236).

use pt_print_render::{
    Bitmap, FontFamily, FontGroup, FontProvider, FontSize, OverviewError, character_properties,
    find_fonts, font_overview, font_properties, unescape_unicode,
};

use crate::{FONT_SAMPLE, ValidationError};

/// The filter without one for the characters: fonts for labels in Latin letters and symbols.
const DEFAULT_FILTER: [&str; 2] = ["latin", "symbols"];

/// The kind of characters of symbol fonts.
const SYMBOLS: &str = DEFAULT_FILTER[1];

/// Switches [`DEFAULT_FILTER`] off.
const ALL: &str = "all";

/// Start of the filter for characters.
const CHARS: &str = "chars=";

/// A word that starts with a colon.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Filter {
    /// One of these properties.
    Any(Vec<String>),
    /// All of these characters.
    Chars(String),
}

impl Filter {
    /// Whether it says which characters the font has, so that the default filter does not apply.
    fn is_for_characters(&self) -> bool {
        match self {
            Self::Chars(_) => true,
            Self::Any(names) => names
                .iter()
                .any(|name| name == ALL || character_properties().contains(&name.as_str())),
        }
    }

    fn matches(&self, font: &FontFamily) -> bool {
        match self {
            Self::Chars(characters) => characters.chars().all(|c| font.details.has(c)),
            Self::Any(names) => {
                let properties = font.properties();
                names
                    .iter()
                    .any(|name| name == ALL || properties.contains(&name.as_str()))
            }
        }
    }
}

/// What `--list-fonts` searches for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontQuery {
    /// Parts of the name, separated by spaces.
    name: String,
    filters: Vec<Filter>,
    /// The words as given, for messages.
    given: String,
}

/// The fonts for a [`FontQuery`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFonts {
    /// The fonts to list.
    pub fonts: Vec<FontFamily>,
    /// Number of the fonts that only the default filter leaves out.
    pub hidden: usize,
}

impl FontQuery {
    /// Reads the values of `--list-fonts`: words separated by spaces; `:chars=` goes up to the end
    /// of its value and may have `\u` (FR-TXT-01b).
    ///
    /// ```
    /// use pt_print_core::FontQuery;
    ///
    /// assert!(FontQuery::parse(&["noto", ":thai,lao", ":mono"]).is_ok());
    /// assert!(FontQuery::parse(&[":wide"]).is_err());
    /// ```
    ///
    /// # Errors
    /// V57 for an unknown property, V49 for an invalid `\u`.
    pub fn parse(values: &[&str]) -> Result<Self, ValidationError> {
        let mut names = Vec::new();
        let mut filters = Vec::new();
        for value in values {
            let mut rest = value.trim_start();
            while !rest.is_empty() {
                if let Some(characters) = characters(rest) {
                    filters.push(Filter::Chars(unescape_unicode(characters, false, false)?));
                    break;
                }
                let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                match word.strip_prefix(':') {
                    Some(properties) => filters.push(any_of(properties)?),
                    None => names.push(word),
                }
                rest = after.trim_start();
            }
        }
        Ok(Self {
            name: names.join(" "),
            filters,
            given: values.join(" ").trim().to_owned(),
        })
    }

    /// The words as they were given.
    pub fn given(&self) -> &str {
        &self.given
    }

    /// The fonts that all words apply to, with `members` also those of the families. Without a
    /// filter for the characters only those for Latin letters or symbols.
    pub fn find(&self, fonts: &mut dyn FontProvider, members: bool) -> FoundFonts {
        let mut found = find_fonts(fonts, &self.name, members);
        found.retain(|font| self.filters.iter().all(|filter| filter.matches(font)));
        let matching = found.len();
        if !self.filters.iter().any(Filter::is_for_characters) {
            let default = Filter::Any(DEFAULT_FILTER.map(str::to_owned).to_vec());
            found.retain(|font| default.matches(font));
        }
        FoundFonts {
            hidden: matching - found.len(),
            fonts: found,
        }
    }
}

impl FontQuery {
    /// The picture of the fonts `found` in `size` with the text `sample` (`-t`), without it with one
    /// that suits each font (FR-EXT-15).
    ///
    /// # Errors
    /// [`OverviewError`] if the picture gets too large.
    pub fn picture(
        &self,
        found: &[FontFamily],
        sample: Option<&str>,
        size: FontSize,
        fonts: &mut dyn FontProvider,
    ) -> Result<Bitmap, OverviewError> {
        let sample = |font: &FontFamily| match sample {
            Some(sample) => sample.to_owned(),
            None => self.sample(font),
        };
        font_overview(found, &sample, size, fonts)
    }

    /// A text for the font: the characters or the script searched for, otherwise [`FONT_SAMPLE`],
    /// for symbol fonts and for fonts without Latin letters some of their own characters.
    fn sample(&self, font: &FontFamily) -> String {
        let details = &font.details;
        let searched = self.filters.iter().find_map(|filter| match filter {
            Filter::Chars(characters) => Some(characters.clone()),
            Filter::Any(names) => names
                .iter()
                .filter(|name| !DEFAULT_FILTER.contains(&name.as_str()))
                .filter(|name| details.characters.contains(&name.as_str()))
                .find_map(|name| details.sample(name)),
        });
        let own = || {
            if details.group == FontGroup::Dingbats {
                details.sample(SYMBOLS)
            } else if FONT_SAMPLE.chars().all(|c| details.has(c)) {
                None
            } else {
                let mut properties = details.characters.iter();
                properties.find_map(|name| details.sample(name))
            }
        };
        searched
            .or_else(own)
            .unwrap_or_else(|| FONT_SAMPLE.to_owned())
    }
}

/// The value of `:chars=` at the start of `text`, if it is not empty.
fn characters(text: &str) -> Option<&str> {
    let (name, value) = text.strip_prefix(':')?.split_at_checked(CHARS.len())?;
    (name.eq_ignore_ascii_case(CHARS) && !value.is_empty()).then_some(value)
}

/// The filter for properties separated by commas.
fn any_of(properties: &str) -> Result<Filter, ValidationError> {
    let names = properties.split(',').map(|name| {
        let lower = name.to_lowercase();
        if lower == ALL
            || character_properties().contains(&lower.as_str())
            || font_properties().contains(&lower.as_str())
        {
            Ok(lower)
        } else {
            Err(ValidationError::UnknownFontProperty(name.to_owned()))
        }
    });
    names.collect::<Result<_, _>>().map(Filter::Any)
}

/// All filters for the message of V57.
pub(crate) fn valid_filters() -> String {
    let characters = character_properties();
    let names = characters.iter().chain(font_properties());
    let names: Vec<String> = names.map(|name| format!(":{name}")).collect();
    format!("{}, :{CHARS}<text>, :{ALL}", names.join(", "))
}

#[cfg(test)]
mod tests {
    use pt_print_render::{FontData, FontDetails, FontError, FontSpec, SystemFonts};

    use super::*;

    /// Fonts that only have details.
    struct Fonts(Vec<FontFamily>);

    impl FontProvider for Fonts {
        fn load(&mut self, _: &FontSpec) -> Result<FontData, FontError> {
            Err(FontError::NotFound(String::new()))
        }

        fn lookup_available(&mut self) -> bool {
            true
        }

        fn families(&mut self, wanted: &dyn Fn(&str) -> bool, _: bool) -> Vec<FontFamily> {
            let fonts = self.0.iter().filter(|font| wanted(&font.name));
            fonts.cloned().collect()
        }

        fn names(&mut self) -> Vec<String> {
            Vec::new()
        }
    }

    fn font(name: &str, group: FontGroup, mono: bool, characters: &[&'static str]) -> FontFamily {
        FontFamily {
            name: name.to_owned(),
            built_in: name == "Text",
            details: FontDetails {
                monospaced: Some(mono),
                group,
                weights: vec!["regular", "bold"],
                italic: name == "Script",
                characters: characters.to_vec(),
                ..FontDetails::default()
            },
        }
    }

    fn find(values: &[&str]) -> (Vec<String>, usize) {
        let mut fonts = Fonts(vec![
            font("Text", FontGroup::Sans, false, &["latin", "greek"]),
            font("Text Mono", FontGroup::Unknown, true, &["latin"]),
            font("Script", FontGroup::Handwriting, false, &["latin"]),
            font("Icons", FontGroup::Dingbats, false, &["symbols"]),
            font("Text Thai", FontGroup::Sans, false, &["thai"]),
            font("Lao Mono", FontGroup::Serif, true, &["lao"]),
        ]);
        let found = FontQuery::parse(values).unwrap().find(&mut fonts, false);
        let names = found.fonts.into_iter().map(|font| font.name).collect();
        (names, found.hidden)
    }

    #[test]
    fn fr_ext_13_filters() {
        for (values, expected, hidden) in [
            // the default filter, also with a word and with other properties
            (&[][..], &["Text", "Text Mono", "Script", "Icons"][..], 2),
            (&["text"], &["Text", "Text Mono"], 1),
            (&["thai"], &[], 1),
            (&[":mono"], &["Text Mono"], 1),
            (&[":dingbats"], &["Icons"], 0),
            // replaced by filters for characters
            (&[":thai"], &["Text Thai"], 0),
            (&["thai", ":all"], &["Text Thai"], 0),
            (&[":symbols"], &["Icons"], 0),
            // a comma is "or", words are "and"
            (&[":thai,lao"], &["Text Thai", "Lao Mono"], 0),
            (&[":thai,lao", ":mono"], &["Lao Mono"], 0),
            (&[":latin", ":greek"], &["Text"], 0),
            (&[":handwriting,unknown"], &["Text Mono", "Script"], 0),
            (&[":built-in"], &["Text"], 0),
            (&[":italic", ":bold"], &["Script"], 0),
            // regardless of case, also in one value
            (&["TEXT :Greek,THAI  :Sans"], &["Text", "Text Thai"], 0),
        ] {
            let expected = expected.iter().map(|&name| name.to_owned()).collect();
            assert_eq!(find(values), (expected, hidden), "{values:?}");
        }
        assert_eq!(find(&[":all"]).0.len(), 6);
    }

    #[test]
    fn fr_ext_13_filter_for_characters() {
        let parse = |values: &[&str]| FontQuery::parse(values).unwrap();
        // up to the end of the value, with commas and spaces
        for (value, characters) in [
            (":chars=ÄÖ,ß x", "ÄÖ,ß x"),
            (r":CHARS=\u03a9", "Ω"),
            ("a :chars=:b", ":b"),
        ] {
            let query = parse(&[value]);
            assert_eq!(query.filters, [Filter::Chars(characters.into())], "{value}");
            assert!(query.filters[0].is_for_characters());
        }
        assert_eq!(parse(&["a :chars=:b", "c"]).name, "a c");
        assert_eq!(parse(&["a", ":mono "]).given(), "a :mono");
    }

    #[test]
    fn fr_ext_15_text_that_suits_the_font() {
        let files = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts");
        let mut fonts = SystemFonts::from_paths([files]);
        for (values, sample) in [
            (&["roboto"][..], FONT_SAMPLE),
            (&["roboto", ":latin"], FONT_SAMPLE),
            (&["roboto", ":mono", ":thai,greek"], "ΑΒΓΔΕΖΗΘΙΚΛΜ"),
            (&["roboto", ":chars=ÄÖ"], "ÄÖ"),
        ] {
            let query = FontQuery::parse(values).unwrap();
            let found = query.find(&mut fonts, false).fonts;
            assert_eq!(query.sample(&found[0]), sample, "{values:?}");
        }
        // symbol fonts show what they have
        let query = FontQuery::parse(&[":dingbats"]).unwrap();
        for font in query.find(&mut fonts, false).fonts {
            let sample = query.sample(&font);
            assert!(sample.chars().all(|c| font.details.has(c)), "{sample}");
            assert_ne!(sample, FONT_SAMPLE);
        }
    }

    #[test]
    fn v57_unknown_property() {
        for (value, name) in [
            (":wide", "wide"),
            (":mono,wide", "wide"),
            (":mono,", ""),
            (":", ""),
            (":chars=", "chars="),
            (":schön", "schön"),
        ] {
            let error = FontQuery::parse(&[value]).unwrap_err();
            assert_eq!(error.id(), "V57", "{value}");
            let start =
                format!("unknown property ':{name}' for --list-fonts, use :latin, :greek, ");
            assert!(error.to_string().starts_with(&start), "{error}");
            assert!(
                error.to_string().ends_with(", :chars=<text>, :all"),
                "{error}"
            );
        }
        let error = FontQuery::parse(&[r":chars=\ud800"]).unwrap_err();
        assert_eq!(error.id(), "V49");
    }
}
