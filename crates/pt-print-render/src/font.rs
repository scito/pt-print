// SPDX-License-Identifier: GPL-3.0-only
//! Fonts (FR-TXT-03): the value of `--font`, lookup of system fonts and font files.
//!
//! The style syntax `<family>[:<style>]…` is parsed here, not by fontconfig, so it is the same on
//! every platform (ADR 0005). Families are found with `fontique` (Linux: fontconfig via dlopen);
//! the face within a family is chosen by the CSS Fonts Level 4 matching rules of `fontique`.
//! Roboto and Roboto Mono are embedded: the default `auto`, and used when they are chosen by name
//! but not installed (FR-PLT-03, Q-34, Q-222).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::embedded;
use fontique::{Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, SourceKind};

/// Weight names of the style syntax (FR-TXT-03).
const WEIGHTS: &[(&str, u16)] = &[
    ("thin", 100),
    ("extralight", 200),
    ("light", 300),
    ("regular", 400),
    ("medium", 500),
    ("semibold", 600),
    ("bold", 700),
    ("extrabold", 800),
    ("black", 900),
];

/// The value of `--font` and `--code-font` for the embedded Roboto or Roboto Mono (Q-222).
pub const AUTO_FONT: &str = "auto";

/// [`AUTO_FONT`] of `--code-font` within the renderer, so that a value names one font.
const AUTO_CODE_FONT: &str = "auto code";

/// An embedded family that `auto` stands for (FR-PLT-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedFamily {
    /// `--font auto`.
    Roboto,
    /// `--code-font auto`.
    RobotoMono,
}

impl EmbeddedFamily {
    /// The name of the family.
    pub fn name(self) -> &'static str {
        match self {
            Self::Roboto => "Roboto",
            Self::RobotoMono => "Roboto Mono",
        }
    }

    fn of(family: &str) -> Option<Self> {
        if family.eq_ignore_ascii_case(AUTO_FONT) {
            Some(Self::Roboto)
        } else if family == AUTO_CODE_FONT {
            Some(Self::RobotoMono)
        } else {
            None
        }
    }
}

/// Family and styles of a font value; the styles start with `:` or are empty.
fn split_styles(font: &str) -> (&str, &str) {
    font.split_at(font.find(':').unwrap_or(font.len()))
}

/// The value of `--code-font` as the renderer looks it up: `auto` is Roboto Mono.
pub(crate) fn code_font(font: &str) -> String {
    match split_styles(font) {
        (family, styles) if family.eq_ignore_ascii_case(AUTO_FONT) => {
            format!("{AUTO_CODE_FONT}{styles}")
        }
        _ => font.to_owned(),
    }
}

/// The font for messages: `Roboto:bold` for `auto:bold` (FR-TXT-03).
pub(crate) fn display_name(font: &str) -> String {
    let (family, styles) = split_styles(font);
    match EmbeddedFamily::of(family) {
        Some(embedded) => format!("{}{styles}", embedded.name()),
        None => font.to_owned(),
    }
}

/// The value as given by the user, for errors about it.
fn display_value(font: &str) -> String {
    match font.strip_prefix(AUTO_CODE_FONT) {
        Some(styles) => format!("{AUTO_FONT}{styles}"),
        None => font.to_owned(),
    }
}

/// Weight of a name without weight style.
pub const REGULAR_WEIGHT: u16 = 400;

/// Slant of a font (FR-TXT-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slant {
    /// Upright.
    #[default]
    Normal,
    /// `italic`.
    Italic,
    /// `oblique`.
    Oblique,
}

/// The value of `--font` (or `--code-font`), parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontSpec {
    /// A font file.
    File(PathBuf),
    /// A family with weight and slant.
    Name {
        /// Family as given (compared without case and spaces).
        family: String,
        /// CSS weight 100…900.
        weight: u16,
        /// Slant.
        slant: Slant,
    },
    /// `auto`: an embedded font, never an installed one (Q-222).
    Embedded {
        /// The family.
        family: EmbeddedFamily,
        /// CSS weight 100…900.
        weight: u16,
        /// Slant.
        slant: Slant,
    },
}

/// Errors when finding or loading a font.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FontError {
    /// FR-TXT-03: unknown style in the name syntax.
    #[error("unknown font style '{style}' in '{font}'")]
    UnknownStyle {
        /// The unknown style.
        style: String,
        /// The whole value.
        font: String,
    },
    /// FR-TXT-03: no such family, or the file cannot be read or parsed.
    #[error("font '{0}' not found")]
    NotFound(String),
}

/// Whether a font value is a file path (FR-TXT-03, V4): contains `/` or `\\` (Windows paths,
/// FR-PLT-03) or ends with `.ttf`, `.otf` or `.ttc` (case-insensitive, Q-50).
pub fn is_font_file(font: &str) -> bool {
    let lower = font.to_ascii_lowercase();
    font.contains(['/', '\\'])
        || [".ttf", ".otf", ".ttc"]
            .iter()
            .any(|ext| lower.ends_with(ext))
}

impl FontSpec {
    /// Parses a font value (FR-TXT-03).
    ///
    /// ```
    /// use pt_print_render::font::{FontSpec, Slant};
    ///
    /// assert_eq!(
    ///     FontSpec::parse("Roboto:Bold:italic").unwrap(),
    ///     FontSpec::Name { family: "Roboto".into(), weight: 700, slant: Slant::Italic }
    /// );
    /// assert!(FontSpec::parse("Roboto:fat").is_err());
    /// ```
    ///
    /// # Errors
    /// [`FontError::UnknownStyle`] for an unknown style.
    pub fn parse(value: &str) -> Result<Self, FontError> {
        if is_font_file(value) {
            return Ok(Self::File(value.into()));
        }
        let mut parts = value.split(':');
        let family = parts.next().unwrap_or_default().to_owned();
        let mut weight = REGULAR_WEIGHT;
        let mut slant = Slant::Normal;
        for style in parts {
            let lower = style.to_ascii_lowercase();
            if let Some((_, value)) = WEIGHTS.iter().find(|(name, _)| *name == lower) {
                weight = *value;
            } else if lower == "italic" {
                slant = Slant::Italic;
            } else if lower == "oblique" {
                slant = Slant::Oblique;
            } else {
                return Err(FontError::UnknownStyle {
                    style: style.to_owned(),
                    font: display_value(value),
                });
            }
        }
        Ok(match EmbeddedFamily::of(&family) {
            Some(family) => Self::Embedded {
                family,
                weight,
                slant,
            },
            None => Self::Name {
                family,
                weight,
                slant,
            },
        })
    }
}

/// A loaded font face.
#[derive(Debug, Clone)]
pub struct FontData {
    /// Content of the font file.
    pub bytes: Arc<[u8]>,
    /// Index of the face in a collection (`.ttc`).
    pub index: u32,
    /// File the face comes from, if known (for `--debug`).
    pub path: Option<PathBuf>,
    /// Requested weight, applied to variable fonts.
    pub weight: u16,
}

/// Finds fonts (NFR-14: injectable, tests use fonts from the repository).
pub trait FontProvider {
    /// Loads the face for `spec`.
    ///
    /// # Errors
    /// [`FontError::NotFound`] if there is no such family or file.
    fn load(&mut self, spec: &FontSpec) -> Result<FontData, FontError>;

    /// Whether the platform font lookup works (FR-TXT-03: else warning, only files work).
    fn lookup_available(&mut self) -> bool;

    /// The families that can be chosen by name, sorted without regard to case (FR-EXT-13).
    fn families(&mut self) -> Vec<FontFamily>;
}

/// A family that `--font` finds by its name (FR-EXT-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily {
    /// The name.
    pub name: String,
    /// Whether the name leads to the embedded font, as no such font is installed (FR-PLT-03).
    pub built_in: bool,
}

/// The families of `fonts` whose name contains every word of `query`, regardless of case; all of
/// them without a word (FR-EXT-13, Q-229).
pub fn find_fonts(fonts: &mut dyn FontProvider, query: &str) -> Vec<FontFamily> {
    let query = query.to_lowercase();
    let mut families = fonts.families();
    families.retain(|family| {
        let name = family.name.to_lowercase();
        query.split_whitespace().all(|word| name.contains(word))
    });
    families
}

/// Font lookup with `fontique`: system fonts, or only the given files (tests); then the embedded
/// fonts, if enabled.
///
/// The font collection is created on first use, so runs without text never touch fontconfig.
pub struct SystemFonts {
    source: Vec<PathBuf>,
    system: bool,
    embedded: bool,
    collection: Option<Collection>,
}

impl std::fmt::Debug for SystemFonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemFonts")
            .field("source", &self.source)
            .field("system", &self.system)
            .field("embedded", &self.embedded)
            .finish_non_exhaustive()
    }
}

impl Default for SystemFonts {
    fn default() -> Self {
        Self::system()
    }
}

impl SystemFonts {
    /// The fonts of the system (Linux: fontconfig, Windows: `DirectWrite`, macOS: `CoreText`),
    /// then the embedded fonts.
    pub fn system() -> Self {
        Self {
            source: Vec::new(),
            system: true,
            embedded: true,
            collection: None,
        }
    }

    /// Only the fonts in `paths` (files or directories), no system fonts and no embedded fonts;
    /// for reproducible tests.
    pub fn from_paths(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Self {
        Self {
            source: paths
                .into_iter()
                .map(|path| path.as_ref().to_owned())
                .collect(),
            system: false,
            embedded: false,
            collection: None,
        }
    }

    /// Also looks in the embedded fonts after the others (FR-PLT-03).
    #[must_use]
    pub fn with_embedded(mut self) -> Self {
        self.embedded = true;
        self
    }

    fn collection(&mut self) -> &mut Collection {
        let (system, source) = (self.system, &self.source);
        self.collection.get_or_insert_with(|| {
            let mut collection = Collection::new(CollectionOptions {
                shared: false,
                system_fonts: system,
            });
            if !source.is_empty() {
                collection.load_fonts_from_paths(source);
            }
            collection
        })
    }
}

/// Family comparison without case and spaces (FR-TXT-03).
fn normalize(family: &str) -> String {
    family
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The embedded face of `family` (FR-PLT-03); `None` for any other family.
fn embedded_font(family: &str, weight: u16, slant: Slant) -> Option<FontData> {
    let bytes = embedded::font(&normalize(family), weight, slant != Slant::Normal)?;
    Some(FontData {
        bytes: bytes.into(),
        index: 0,
        path: None,
        weight,
    })
}

fn load_file(path: &Path, weight: u16) -> Result<FontData, FontError> {
    let bytes = std::fs::read(path).map_err(|_| FontError::NotFound(path.display().to_string()))?;
    if swash::FontRef::from_index(&bytes, 0).is_none() {
        return Err(FontError::NotFound(path.display().to_string()));
    }
    Ok(FontData {
        bytes: bytes.into(),
        index: 0,
        path: Some(path.to_owned()),
        weight,
    })
}

/// The face of `family` in `collection` that matches weight and slant best; `None` without such
/// a family.
fn find(collection: &mut Collection, family: &str, weight: u16, slant: Slant) -> Option<FontData> {
    let wanted = normalize(family);
    let name = collection
        .family_names()
        .find(|name| normalize(name) == wanted)
        .map(str::to_owned)?;
    let info = collection.family_by_name(&name)?;
    let style = match slant {
        Slant::Normal => FontStyle::Normal,
        Slant::Italic => FontStyle::Italic,
        Slant::Oblique => FontStyle::Oblique(None),
    };
    // No synthetic bold or italic (FR-TXT-03).
    let font = info.match_font(
        FontWidth::NORMAL,
        style,
        FontWeight::new(f32::from(weight)),
        false,
    )?;
    let path = match font.source().kind() {
        SourceKind::Path(path) => Some(path.to_path_buf()),
        SourceKind::Memory(_) => None,
    };
    let blob = font.load(None)?;
    Some(FontData {
        bytes: blob.as_ref().into(),
        index: font.index(),
        path,
        weight,
    })
}

impl FontProvider for SystemFonts {
    fn load(&mut self, spec: &FontSpec) -> Result<FontData, FontError> {
        let (family, weight, slant) = match spec {
            FontSpec::File(path) => return load_file(path, REGULAR_WEIGHT),
            FontSpec::Embedded {
                family,
                weight,
                slant,
            } => {
                return embedded_font(family.name(), *weight, *slant)
                    .ok_or_else(|| FontError::NotFound(family.name().to_owned()));
            }
            FontSpec::Name {
                family,
                weight,
                slant,
            } => (family, *weight, *slant),
        };
        let found = find(self.collection(), family, weight, slant);
        // Chosen by name: an installed font wins, the embedded ones stand in for missing families.
        let found = match found {
            None if self.embedded => embedded_font(family, weight, slant),
            found => found,
        };
        found.ok_or_else(|| FontError::NotFound(family.clone()))
    }

    /// Whether the platform lookup (or the given paths) has fonts; the embedded fonts do not
    /// count.
    fn lookup_available(&mut self) -> bool {
        self.collection().family_names().next().is_some()
    }

    fn families(&mut self) -> Vec<FontFamily> {
        let mut families: Vec<FontFamily> = self
            .collection()
            .family_names()
            .map(|name| FontFamily {
                name: name.to_owned(),
                built_in: false,
            })
            .collect();
        if self.embedded {
            // An installed font wins (Q-222): its name does not lead to the embedded one.
            let stand_in: Vec<FontFamily> = embedded::FAMILIES
                .iter()
                .filter(|name| {
                    let wanted = normalize(name);
                    !families.iter().any(|f| normalize(&f.name) == wanted)
                })
                .map(|&name| FontFamily {
                    name: name.to_owned(),
                    built_in: true,
                })
                .collect();
            families.extend(stand_in);
        }
        families.sort_by_cached_key(|family| (family.name.to_lowercase(), family.name.clone()));
        families.dedup();
        families
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_fonts() -> SystemFonts {
        SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")])
    }

    #[test]
    fn fr_txt_03_file_or_name() {
        assert_eq!(
            FontSpec::parse("/x/y").unwrap(),
            FontSpec::File("/x/y".into())
        );
        assert_eq!(
            FontSpec::parse("a.TTC").unwrap(),
            FontSpec::File("a.TTC".into())
        );
        assert_eq!(
            FontSpec::parse("DejaVu Sans").unwrap(),
            FontSpec::Name {
                family: "DejaVu Sans".into(),
                weight: 400,
                slant: Slant::Normal
            }
        );
    }

    #[test]
    fn fr_txt_03_styles() {
        for (name, weight) in WEIGHTS {
            let spec = FontSpec::parse(&format!("X:{}", name.to_uppercase())).unwrap();
            assert!(matches!(spec, FontSpec::Name { weight: w, .. } if w == *weight));
        }
        assert!(matches!(
            FontSpec::parse("X:oblique:light").unwrap(),
            FontSpec::Name {
                weight: 300,
                slant: Slant::Oblique,
                ..
            }
        ));
        assert_eq!(
            FontSpec::parse("Roboto:bold:wide").unwrap_err().to_string(),
            "unknown font style 'wide' in 'Roboto:bold:wide'"
        );
    }

    #[test]
    fn fr_txt_03_family_ignores_case_and_spaces() {
        let mut fonts = test_fonts();
        assert!(fonts.lookup_available());
        let regular = fonts.load(&FontSpec::parse("ro bo TO").unwrap()).unwrap();
        assert!(regular.path.unwrap().ends_with("Roboto-Regular.ttf"));
    }

    #[test]
    fn fr_txt_03_style_selects_face() {
        let mut fonts = test_fonts();
        let bold_italic = fonts
            .load(&FontSpec::parse("Roboto:bold:italic").unwrap())
            .unwrap();
        assert!(bold_italic.path.unwrap().ends_with("Roboto-BoldItalic.ttf"));
        // nearest face: no black weight in the test fonts -> bold
        let black = fonts
            .load(&FontSpec::parse("Roboto:black").unwrap())
            .unwrap();
        assert!(black.path.unwrap().ends_with("Roboto-Bold.ttf"));
    }

    #[test]
    fn fr_txt_03_not_found() {
        let mut fonts = test_fonts();
        assert_eq!(
            fonts
                .load(&FontSpec::parse("Comic Sans").unwrap())
                .unwrap_err()
                .to_string(),
            "font 'Comic Sans' not found"
        );
        assert!(matches!(
            fonts.load(&FontSpec::parse("/no/such.ttf").unwrap()),
            Err(FontError::NotFound(_))
        ));
    }

    fn names(families: &[FontFamily]) -> Vec<&str> {
        families.iter().map(|family| family.name.as_str()).collect()
    }

    #[test]
    fn fr_ext_13_families_that_can_be_chosen() {
        let mut fonts = test_fonts();
        let all = find_fonts(&mut fonts, "");
        let mut sorted = names(&all);
        sorted.sort_by_key(|name| name.to_lowercase());
        assert_eq!(names(&all), sorted);
        for family in &all {
            let spec = FontSpec::parse(&family.name).unwrap();
            assert!(fonts.load(&spec).is_ok(), "{family:?}");
        }
        // every word anywhere in the name, regardless of case
        assert_eq!(
            names(&find_fonts(&mut fonts, "OBOT")),
            ["Roboto", "Roboto Mono"]
        );
        assert_eq!(
            names(&find_fonts(&mut fonts, " mono  rob ")),
            ["Roboto Mono"]
        );
        assert_eq!(names(&find_fonts(&mut fonts, "roboto comic")), [""; 0]);
    }

    #[test]
    fn fr_ext_13_built_in_only_where_the_name_leads_to_it() {
        let mut embedded = SystemFonts::from_paths(Vec::<PathBuf>::new()).with_embedded();
        let families = embedded.families();
        assert_eq!(names(&families), ["Noto Emoji", "Roboto", "Roboto Mono"]);
        for family in &families {
            assert!(family.built_in, "{family:?}");
            let font = embedded.load(&FontSpec::parse(&family.name).unwrap());
            assert_eq!(font.unwrap().path, None, "{family:?}");
        }
        // Q-229 (5): installed fonts are chosen by name, one line each
        let mut installed = test_fonts().with_embedded();
        assert_eq!(installed.families(), test_fonts().families());
        assert!(installed.families().iter().all(|family| !family.built_in));
    }

    #[test]
    fn fr_txt_03_lookup_unavailable_without_fonts() {
        let mut fonts = SystemFonts::from_paths(Vec::<PathBuf>::new());
        assert!(!fonts.lookup_available());
        assert!(!fonts.with_embedded().lookup_available());
    }

    #[test]
    fn fr_plt_03_windows_paths_are_files() {
        assert!(is_font_file(r"C:\Windows\Fonts\arial"));
        assert!(is_font_file(r"fonts\label"));
        assert!(!is_font_file("Roboto:bold"));
    }

    #[test]
    fn fr_txt_03_auto_is_the_embedded_font() {
        // Q-222: also if Roboto is installed, and without any system font
        for mut fonts in [test_fonts(), SystemFonts::from_paths(Vec::<PathBuf>::new())] {
            for (value, name) in [
                ("auto", "Roboto"),
                ("Auto:bold", "Roboto:bold"),
                ("auto:italic", "Roboto:italic"),
                ("auto:bold:italic", "Roboto:bold:italic"),
            ] {
                for (value, name) in [
                    (value.to_owned(), name.to_owned()),
                    (code_font(value), name.replace("Roboto", "Roboto Mono")),
                ] {
                    let font = fonts.load(&FontSpec::parse(&value).unwrap()).unwrap();
                    assert_eq!(font.path, None, "{value}");
                    let file = test_fonts().load(&FontSpec::parse(&name).unwrap()).unwrap();
                    assert!(font.bytes == file.bytes, "{value}");
                    assert_eq!(display_name(&value), name);
                }
            }
        }
        // other values stay as they are, a file named auto is a file
        for value in ["Roboto:bold", "./auto", "Automobile"] {
            assert_eq!(
                (code_font(value), display_name(value)),
                (value.into(), value.into())
            );
            assert!(!matches!(
                FontSpec::parse(value).unwrap(),
                FontSpec::Embedded { .. }
            ));
        }
        for value in ["auto:fat".to_owned(), code_font("auto:fat")] {
            assert_eq!(
                FontSpec::parse(&value).unwrap_err().to_string(),
                "unknown font style 'fat' in 'auto:fat'"
            );
        }
    }

    /// The embedded faces are the files of `tests/fonts`, chosen as if these were installed.
    #[test]
    fn fr_plt_03_embedded_faces_as_installed() {
        let mut embedded = SystemFonts::from_paths(Vec::<PathBuf>::new()).with_embedded();
        let mut installed = test_fonts();
        for family in ["Roboto", "Roboto Mono"] {
            for weight in (100..=900).step_by(50) {
                for slant in [Slant::Normal, Slant::Italic, Slant::Oblique] {
                    let spec = FontSpec::Name {
                        family: family.to_owned(),
                        weight,
                        slant,
                    };
                    let (own, file) = (embedded.load(&spec), installed.load(&spec));
                    let (own, file) = (own.unwrap(), file.unwrap());
                    assert!(own.bytes == file.bytes, "{spec:?}: {:?}", file.path);
                    assert_eq!((own.index, own.weight), (file.index, file.weight));
                }
            }
        }
    }

    #[test]
    fn fr_plt_03_embedded_fonts_stand_in() {
        let mut fonts = SystemFonts::from_paths(Vec::<PathBuf>::new()).with_embedded();
        for (value, weight) in [
            ("Roboto", 400),
            ("roboto:bold:italic", 700),
            ("Roboto Mono:bold", 700),
            // Q-218: all weights in one file
            ("Noto Emoji", 400),
            ("NotoEmoji:bold", 700),
        ] {
            let font = fonts.load(&FontSpec::parse(value).unwrap()).unwrap();
            assert_eq!((font.weight, font.path), (weight, None), "{value}");
            assert!(swash::FontRef::from_index(&font.bytes, 0).is_some());
        }
        // no silent replacement of another font
        assert_eq!(
            fonts
                .load(&FontSpec::parse("DejaVu Sans").unwrap())
                .unwrap_err(),
            FontError::NotFound("DejaVu Sans".into())
        );
        // an installed font wins
        let mut fonts = test_fonts().with_embedded();
        let font = fonts.load(&FontSpec::parse("Roboto").unwrap()).unwrap();
        assert!(font.path.is_some());
    }
}
