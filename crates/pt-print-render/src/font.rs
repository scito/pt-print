//! Fonts (FA-TXT-03): the value of `--font`, lookup of system fonts and font files.
//!
//! The style syntax `<family>[:<style>]…` is parsed here, not by fontconfig, so it is the same on
//! every platform (ADR 0005). Families are found with `fontique` (Linux: fontconfig via dlopen);
//! the face within a family is chosen by the CSS Fonts Level 4 matching rules of `fontique`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use fontique::{Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, SourceKind};

/// Weight names of the style syntax (FA-TXT-03).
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

/// Weight of a name without weight style.
pub const REGULAR_WEIGHT: u16 = 400;

/// Slant of a font (FA-TXT-03).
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
}

/// Errors when finding or loading a font.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FontError {
    /// FA-TXT-03: unknown style in the name syntax.
    #[error("unknown font style '{style}' in '{font}'")]
    UnknownStyle {
        /// The unknown style.
        style: String,
        /// The whole value.
        font: String,
    },
    /// FA-TXT-03: no such family, or the file cannot be read or parsed.
    #[error("font '{0}' not found")]
    NotFound(String),
}

/// Whether a font value is a file path (FA-TXT-03, V4): contains `/` or ends with `.ttf`, `.otf`
/// or `.ttc` (case-insensitive, Q-50).
pub fn is_font_file(font: &str) -> bool {
    let lower = font.to_ascii_lowercase();
    font.contains('/')
        || [".ttf", ".otf", ".ttc"]
            .iter()
            .any(|ext| lower.ends_with(ext))
}

impl FontSpec {
    /// Parses a font value (FA-TXT-03).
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
                    font: value.to_owned(),
                });
            }
        }
        Ok(Self::Name {
            family,
            weight,
            slant,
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

/// Finds fonts (NFA-14: injectable, tests use fonts from the repository).
pub trait FontProvider {
    /// Loads the face for `spec`.
    ///
    /// # Errors
    /// [`FontError::NotFound`] if there is no such family or file.
    fn load(&mut self, spec: &FontSpec) -> Result<FontData, FontError>;

    /// Whether the platform font lookup works (FA-TXT-03: else warning, only files work).
    fn lookup_available(&mut self) -> bool;
}

/// Font lookup with `fontique`: system fonts, or only the given files (tests).
///
/// The font collection is created on first use, so runs without text never touch fontconfig.
pub struct SystemFonts {
    source: Vec<PathBuf>,
    system: bool,
    collection: Option<Collection>,
}

impl std::fmt::Debug for SystemFonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemFonts")
            .field("source", &self.source)
            .field("system", &self.system)
            .finish_non_exhaustive()
    }
}

impl Default for SystemFonts {
    fn default() -> Self {
        Self::system()
    }
}

impl SystemFonts {
    /// The fonts of the system (Linux: fontconfig).
    pub fn system() -> Self {
        Self {
            source: Vec::new(),
            system: true,
            collection: None,
        }
    }

    /// Only the fonts in `paths` (files or directories), no system fonts; for reproducible tests.
    pub fn from_paths(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Self {
        Self {
            source: paths
                .into_iter()
                .map(|path| path.as_ref().to_owned())
                .collect(),
            system: false,
            collection: None,
        }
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

/// Family comparison without case and spaces (FA-TXT-03).
fn normalize(family: &str) -> String {
    family
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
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

impl FontProvider for SystemFonts {
    fn load(&mut self, spec: &FontSpec) -> Result<FontData, FontError> {
        let (family, weight, slant) = match spec {
            FontSpec::File(path) => return load_file(path, REGULAR_WEIGHT),
            FontSpec::Name {
                family,
                weight,
                slant,
            } => (family, *weight, *slant),
        };
        let wanted = normalize(family);
        let collection = self.collection();
        let name = collection
            .family_names()
            .find(|name| normalize(name) == wanted)
            .map(str::to_owned)
            .ok_or_else(|| FontError::NotFound(family.clone()))?;
        let info = collection
            .family_by_name(&name)
            .ok_or_else(|| FontError::NotFound(family.clone()))?;
        let style = match slant {
            Slant::Normal => FontStyle::Normal,
            Slant::Italic => FontStyle::Italic,
            Slant::Oblique => FontStyle::Oblique(None),
        };
        // No synthetic bold or italic (FA-TXT-03).
        let font = info
            .match_font(
                FontWidth::NORMAL,
                style,
                FontWeight::new(f32::from(weight)),
                false,
            )
            .ok_or_else(|| FontError::NotFound(family.clone()))?;
        let path = match font.source().kind() {
            SourceKind::Path(path) => Some(path.to_path_buf()),
            SourceKind::Memory(_) => None,
        };
        let blob = font
            .load(None)
            .ok_or_else(|| FontError::NotFound(family.clone()))?;
        Ok(FontData {
            bytes: blob.as_ref().into(),
            index: font.index(),
            path,
            weight,
        })
    }

    fn lookup_available(&mut self) -> bool {
        self.collection().family_names().next().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_fonts() -> SystemFonts {
        SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")])
    }

    #[test]
    fn fa_txt_03_file_or_name() {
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
    fn fa_txt_03_styles() {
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
    fn fa_txt_03_family_ignores_case_and_spaces() {
        let mut fonts = test_fonts();
        assert!(fonts.lookup_available());
        let regular = fonts.load(&FontSpec::parse("ro bo TO").unwrap()).unwrap();
        assert!(regular.path.unwrap().ends_with("Roboto-Regular.ttf"));
    }

    #[test]
    fn fa_txt_03_style_selects_face() {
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
    fn fa_txt_03_not_found() {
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

    #[test]
    fn fa_txt_03_lookup_unavailable_without_fonts() {
        let mut fonts = SystemFonts::from_paths(Vec::<PathBuf>::new());
        assert!(!fonts.lookup_available());
    }
}
