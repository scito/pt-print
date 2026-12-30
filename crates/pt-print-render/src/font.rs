// SPDX-License-Identifier: GPL-3.0-only
//! Fonts (FR-TXT-03): the value of `--font`, lookup of system fonts and font files.
//!
//! The style syntax `<family>[:<style>]…` is parsed here, not by fontconfig, so it is the same on
//! every platform (ADR 0005). Families are found with `fontique` (Linux: fontconfig via dlopen);
//! the face within a family is chosen by the CSS Fonts Level 4 matching rules of `fontique`.
//! Roboto and Roboto Mono are embedded: the default `auto`, and used when they are chosen by name
//! but not installed (FR-PLT-03, Q-34, Q-222).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::embedded;
use crate::font_details::{FontDetails, FontGroup};
use fontique::{
    Collection, CollectionOptions, FamilyId, FamilyInfo, FontInfo, FontStyle, FontWeight,
    FontWidth, SourceKind,
};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider, Tag};

/// Weight names of the style syntax (FR-TXT-03).
const WEIGHTS: &[(&str, u16)] = &[
    ("thin", 100),
    ("extralight", 200),
    ("light", 300),
    ("regular", 400),
    ("medium", 500),
    ("semibold", 600),
    ("bold", BOLD_WEIGHT),
    ("extrabold", 800),
    ("black", 900),
];

/// The value of `--font` and `--code-font` for the embedded Roboto or Roboto Mono (Q-222).
pub const AUTO_FONT: &str = "auto";

/// An embedded family that `auto` stands for (FR-PLT-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
}

/// Weight of a name without weight style.
pub const REGULAR_WEIGHT: u16 = 400;

/// Weight of the style `bold`.
const BOLD_WEIGHT: u16 = 700;

/// Slant of a font (FR-TXT-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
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
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
    /// Parses a font value (FR-TXT-03); `auto` is Roboto.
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
        Self::parse_with(value, EmbeddedFamily::Roboto)
    }

    /// Parses a font value with the family that `auto` stands for.
    fn parse_with(value: &str, auto: EmbeddedFamily) -> Result<Self, FontError> {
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
        Ok(if family.eq_ignore_ascii_case(AUTO_FONT) {
            Self::Embedded {
                family: auto,
                weight,
                slant,
            }
        } else {
            Self::Name {
                family,
                weight,
                slant,
            }
        })
    }

    /// Weight and slant; a file has none.
    fn style(&mut self) -> Option<(&mut u16, &mut Slant)> {
        match self {
            Self::File(_) => None,
            Self::Name { weight, slant, .. } | Self::Embedded { weight, slant, .. } => {
                Some((weight, slant))
            }
        }
    }
}

/// A font to look up with its name for messages (FR-TXT-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedFont {
    pub spec: FontSpec,
    /// The value as given, with the name of the family for `auto`, and the styles added.
    pub name: String,
}

impl NamedFont {
    /// The value of `--font` or a font of `--symbol-fonts`: `auto` is Roboto.
    pub fn text(value: &str) -> Result<Self, FontError> {
        Self::new(value, EmbeddedFamily::Roboto)
    }

    /// The value of `--code-font`: `auto` is Roboto Mono (FR-MD-07).
    pub fn code(value: &str) -> Result<Self, FontError> {
        Self::new(value, EmbeddedFamily::RobotoMono)
    }

    fn new(value: &str, auto: EmbeddedFamily) -> Result<Self, FontError> {
        let spec = FontSpec::parse_with(value, auto)?;
        let name = match &spec {
            FontSpec::Embedded { family, .. } => {
                format!("{}{}", family.name(), &value[AUTO_FONT.len()..])
            }
            FontSpec::File(_) | FontSpec::Name { .. } => value.to_owned(),
        };
        Ok(Self { spec, name })
    }

    /// The font in bold and in italic, for the sections of Markdown (FR-MD-06). There are no files
    /// in Markdown (V4).
    pub fn with_styles(mut self, bold: bool, italic: bool) -> Self {
        let Some((weight, slant)) = self.spec.style() else {
            return self;
        };
        if bold {
            *weight = BOLD_WEIGHT;
            self.name.push_str(":bold");
        }
        if italic {
            *slant = Slant::Italic;
            self.name.push_str(":italic");
        }
        self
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
    /// The family, if none of its faces has the name asked for and the closest one was taken
    /// (Q-232).
    pub closest_in: Option<String>,
}

impl FontData {
    /// The first face of a font in memory with this weight.
    pub fn new(bytes: impl Into<Arc<[u8]>>, weight: u16) -> Self {
        Self {
            bytes: bytes.into(),
            index: 0,
            path: None,
            weight,
            closest_in: None,
        }
    }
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

    /// The fonts that can be loaded by a name for which `wanted` is true, sorted without regard to
    /// case (FR-EXT-13): with `members` all names, otherwise not those of the members of a family,
    /// such as `Noto Sans Mono Black`, whose own name is `wanted` too (Q-236).
    fn families(&mut self, wanted: &dyn Fn(&str) -> bool, members: bool) -> Vec<FontFamily>;

    /// All names of [`FontProvider::families`], sorted, at once: without the check whether `load`
    /// finds them, which takes more than a second for thousands of fonts (FR-EXT-12).
    fn names(&mut self) -> Vec<String>;
}

/// A family, or a member of one, that `--font` finds by its name (FR-EXT-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily {
    /// The name.
    pub name: String,
    /// Whether the name leads to the embedded font, as no such font is installed (FR-PLT-03).
    pub built_in: bool,
    /// What is known about it.
    pub details: FontDetails,
}

impl FontFamily {
    /// Its properties for the filters: characters, group, widths, weights and source.
    pub fn properties(&self) -> Vec<&'static str> {
        let details = &self.details;
        let mut names = details.characters.clone();
        names.push(details.group.name());
        names.extend(details.monospaced.map(widths_name));
        names.extend(&details.weights);
        names.extend(details.italic.then_some(ITALIC));
        names.push(self.source());
        names
    }

    /// `built-in` or `installed`.
    pub fn source(&self) -> &'static str {
        SOURCES[usize::from(self.built_in)]
    }
}

const SOURCES: [&str; 2] = ["installed", "built-in"];
const WIDTHS: [&str; 2] = ["proportional", "mono"];
const ITALIC: &str = "italic";

/// `mono` or `proportional`.
pub fn widths_name(monospaced: bool) -> &'static str {
    WIDTHS[usize::from(monospaced)]
}

/// The names of [`FontFamily::properties`] except those of [`crate::character_properties`].
pub fn font_properties() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let groups = FontGroup::ALL.into_iter().map(FontGroup::name);
        let weights = WEIGHTS.iter().map(|(name, _)| *name);
        groups
            .chain(WIDTHS.into_iter().rev())
            .chain(weights)
            .chain([ITALIC])
            .chain(SOURCES)
            .collect()
    })
}

/// The families of `fonts` whose name contains every word of `query`, regardless of case; all of
/// them without a word (FR-EXT-13, Q-229). With `members` also the names of their members.
pub fn find_fonts(fonts: &mut dyn FontProvider, query: &str, members: bool) -> Vec<FontFamily> {
    let query = query.to_lowercase();
    let wanted = |name: &str| {
        let name = name.to_lowercase();
        query.split_whitespace().all(|word| name.contains(word))
    };
    fonts.families(&wanted, members)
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
    Some(FontData::new(bytes, weight))
}

fn load_file(path: &Path, weight: u16) -> Result<FontData, FontError> {
    let bytes = std::fs::read(path).map_err(|_| FontError::NotFound(path.display().to_string()))?;
    if swash::FontRef::from_index(&bytes, 0).is_none() {
        return Err(FontError::NotFound(path.display().to_string()));
    }
    Ok(FontData {
        path: Some(path.to_owned()),
        ..FontData::new(bytes, weight)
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
    let (font, weight, closest) = if normalize(info.name()) == wanted {
        (closest_face(&info, style, weight)?, weight, false)
    } else {
        match named_face(&info, &face_names(&info), &wanted, slant, weight) {
            Some((font, weight)) => (font, weight, false),
            None => (closest_face(&info, style, weight)?, weight, true),
        }
    };
    let path = match font.source().kind() {
        SourceKind::Path(path) => Some(path.to_path_buf()),
        SourceKind::Memory(_) => None,
    };
    let blob = font.load(None)?;
    Some(FontData {
        index: font.index(),
        path,
        closest_in: closest.then(|| info.name().to_owned()),
        ..FontData::new(blob.as_ref(), weight)
    })
}

/// The face of the family that matches best; no synthetic bold or italic (FR-TXT-03).
fn closest_face(info: &FamilyInfo, style: FontStyle, weight: u16) -> Option<&FontInfo> {
    let weight = FontWeight::new(f32::from(weight));
    info.match_font(FontWidth::NORMAL, style, weight, false)
}

/// The best face among those that have the normalized name `wanted` themselves, with the weight
/// to apply: `Noto Sans Mono Black` is one face of the family `Noto Sans Mono`, but `fontique`
/// only knows it as another name of the whole family (Q-232).
fn named_face<'a>(
    info: &'a FamilyInfo,
    faces: &[FaceNames],
    wanted: &str,
    slant: Slant,
    weight: u16,
) -> Option<(&'a FontInfo, u16)> {
    let named = info.fonts().iter().zip(faces).filter_map(|(font, names)| {
        let of_family = names.names_family(wanted)?;
        // The name of a variable font for old programs is that of its default weight.
        let default = font.axes().iter().find(|axis| axis.tag == *b"wght");
        let applied = match default {
            Some(axis) if !of_family && weight == REGULAR_WEIGHT => css_weight(axis.default),
            _ => weight,
        };
        let has = match default {
            Some(_) => applied,
            None => css_weight(font.weight().value()),
        };
        let upright = font.style() == FontStyle::Normal;
        let key = (
            upright != (slant == Slant::Normal),
            css_weight((font.width().ratio() - 1.0).abs() * 100.0),
            weight_order(weight, has),
        );
        Some((key, font, applied))
    });
    let (_, font, weight) = named.min_by_key(|(key, ..)| *key)?;
    Some((font, weight))
}

/// The normalized family names in the file of a face.
#[derive(Debug, Default)]
struct FaceNames {
    /// Names of the whole family (`name` IDs 16 and 21).
    family: Vec<String>,
    /// Names for programs that know no more than four styles (ID 1).
    four_styles: Vec<String>,
}

impl FaceNames {
    fn read(font: &FontInfo) -> Option<Self> {
        let blob = font.load(None)?;
        let face = FontRef::from_index(blob.as_ref(), font.index()).ok()?;
        let names = |id: StringId| {
            face.localized_strings(id)
                .map(|name| normalize(&name.chars().collect::<String>()))
        };
        Some(Self {
            family: names(StringId::TYPOGRAPHIC_FAMILY_NAME)
                .chain(names(StringId::WWS_FAMILY_NAME))
                .collect(),
            four_styles: names(StringId::FAMILY_NAME).collect(),
        })
    }

    /// Whether the face has the normalized family name `wanted`: `Some(true)` as the name of the
    /// whole family, `Some(false)` only as the name for programs with four styles.
    fn names_family(&self, wanted: &str) -> Option<bool> {
        let has = |names: &[String]| names.iter().any(|name| name == wanted);
        if has(&self.family) {
            Some(true)
        } else {
            has(&self.four_styles).then_some(false)
        }
    }
}

/// The names of every face of the family, in the order of [`FamilyInfo::fonts`]; none for a file
/// that cannot be read.
fn face_names(info: &FamilyInfo) -> Vec<FaceNames> {
    let faces = info.fonts().iter();
    faces
        .map(|font| FaceNames::read(font).unwrap_or_default())
        .collect()
}

/// The details of the family or its member with the normalized name `wanted`: weights and italic
/// of all its faces, the others of the face that `find` chooses (Q-236).
fn installed_details(
    info: &FamilyInfo,
    wanted: &str,
    names_of: &mut HashMap<FamilyId, Vec<FaceNames>>,
) -> FontDetails {
    let closest = || closest_face(info, FontStyle::Normal, REGULAR_WEIGHT);
    let mut faces: Vec<(&FontInfo, bool)> = Vec::new();
    let chosen = if normalize(info.name()) == wanted {
        faces.extend(info.fonts().iter().map(|font| (font, true)));
        closest()
    } else {
        let names = names_of
            .entry(info.id())
            .or_insert_with(|| face_names(info));
        faces.extend(
            info.fonts()
                .iter()
                .zip(names.iter())
                .filter_map(|(font, names)| Some((font, names.names_family(wanted)?))),
        );
        match named_face(info, names, wanted, Slant::Normal, REGULAR_WEIGHT) {
            Some((font, _)) => Some(font),
            None => closest().inspect(|font| faces.push((font, true))),
        }
    };
    let blob = chosen.and_then(|font| font.load(None));
    let bytes = blob.as_ref().map_or(&[][..], |blob| blob.as_ref());
    let mut details = FontDetails::read(bytes, chosen.map_or(0, FontInfo::index));
    details.path = chosen.and_then(|font| match font.source().kind() {
        SourceKind::Path(path) => Some(path.to_path_buf()),
        SourceKind::Memory(_) => None,
    });
    details.italic = faces.iter().any(|(font, _)| {
        font.style() != FontStyle::Normal || font.has_slant_axis() || font.has_italic_axis()
    });
    details.weights = weight_names(faces.iter().map(|&(font, of_family)| {
        match font.axes().iter().find(|axis| axis.tag == *b"wght") {
            Some(axis) if of_family => (css_weight(axis.min), css_weight(axis.max)),
            Some(axis) => (css_weight(axis.default), css_weight(axis.default)),
            None => {
                let weight = css_weight(font.weight().value());
                (weight, weight)
            }
        }
    }));
    details
}

/// The details of an embedded family: Noto Emoji has all weights in one file, the others regular
/// and bold, each also italic.
fn embedded_details(name: &str) -> FontDetails {
    let font = embedded_font(name, REGULAR_WEIGHT, Slant::Normal);
    let bytes = font.as_ref().map_or(&[][..], |font| &font.bytes);
    let mut details = FontDetails::read(bytes, 0);
    let axes = FontRef::new(bytes).map(|font| font.axes());
    let weights = axes
        .ok()
        .and_then(|axes| axes.get_by_tag(Tag::new(b"wght")));
    details.italic = weights.is_none();
    details.weights = match weights {
        Some(weights) => weight_names([(
            css_weight(weights.min_value()),
            css_weight(weights.max_value()),
        )]),
        None => weight_names([(REGULAR_WEIGHT, REGULAR_WEIGHT), (700, 700)]),
    };
    details
}

/// The names of the weights in these ranges from light to heavy; a weight between two names gets
/// the closest one.
fn weight_names(ranges: impl IntoIterator<Item = (u16, u16)>) -> Vec<&'static str> {
    let mut found = [false; WEIGHTS.len()];
    for (min, max) in ranges {
        for (found, (_, weight)) in found.iter_mut().zip(WEIGHTS) {
            *found |= (min..=max).contains(weight);
        }
        for end in [min, max] {
            let by_distance = WEIGHTS.iter().enumerate();
            let closest = by_distance.min_by_key(|(_, (_, weight))| weight.abs_diff(end));
            if let Some((index, _)) = closest {
                found[index] = true;
            }
        }
    }
    let names = WEIGHTS.iter().zip(found);
    names
        .filter(|(_, found)| *found)
        .map(|((name, _), _)| *name)
        .collect()
}

/// A weight or another small number of a font as a whole number.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn css_weight(value: f32) -> u16 {
    value.round().clamp(0.0, 1000.0) as u16
}

/// Order of the weights a face `has` for `wanted`, the best first (CSS Fonts Level 4, 5.2).
fn weight_order(wanted: u16, has: u16) -> (u8, u16) {
    let distance = has.abs_diff(wanted);
    let group = match wanted {
        400..=500 if (wanted..=500).contains(&has) => 0,
        400..=500 if has < wanted => 1,
        400..=500 => 2,
        ..400 => u8::from(has > wanted),
        _ => u8::from(has < wanted),
    };
    (group, distance)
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

    fn families(&mut self, wanted: &dyn Fn(&str) -> bool, members: bool) -> Vec<FontFamily> {
        let collection = self.collection();
        let names = collection.family_names().filter(|name| wanted(name));
        let names: Vec<String> = names.map(str::to_owned).collect();
        // Not those that `load` does not find, e.g. Type 1 fonts (Q-232).
        let mut found: Vec<(String, FamilyInfo)> = names
            .into_iter()
            .filter_map(|name| collection.family_by_name(&name).map(|info| (name, info)))
            .collect();
        if !members {
            let is_family =
                |name: &str, info: &FamilyInfo| normalize(info.name()) == normalize(name);
            let families: HashSet<_> = found
                .iter()
                .filter(|(name, info)| is_family(name, info))
                .map(|(_, info)| info.id())
                .collect();
            found.retain(|(name, info)| is_family(name, info) || !families.contains(&info.id()));
        }
        // The names in the files of a family are read once, not for each of its members.
        let mut names_of = HashMap::new();
        let mut families: Vec<FontFamily> = found
            .into_iter()
            .map(|(name, info)| FontFamily {
                details: installed_details(&info, &normalize(&name), &mut names_of),
                name,
                built_in: false,
            })
            .collect();
        if self.embedded {
            // An installed font wins (Q-222): its name does not lead to the embedded one.
            let stand_in: Vec<FontFamily> = embedded::FAMILIES
                .iter()
                .filter(|name| wanted(name))
                .filter(|name| {
                    let wanted = normalize(name);
                    !families.iter().any(|f| normalize(&f.name) == wanted)
                })
                .map(|&name| FontFamily {
                    name: name.to_owned(),
                    built_in: true,
                    details: embedded_details(name),
                })
                .collect();
            families.extend(stand_in);
        }
        families.sort_by_cached_key(|family| (family.name.to_lowercase(), family.name.clone()));
        families.dedup();
        families
    }

    fn names(&mut self) -> Vec<String> {
        let names = self.collection().family_names();
        let mut names: Vec<String> = names.map(str::to_owned).collect();
        if self.embedded {
            names.extend(embedded::FAMILIES.iter().map(|&name| name.to_owned()));
        }
        names.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts");

    fn test_fonts() -> SystemFonts {
        SystemFonts::from_paths([FONTS])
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
        let all = find_fonts(&mut fonts, "", false);
        let mut sorted = names(&all);
        sorted.sort_by_key(|name| name.to_lowercase());
        assert_eq!(names(&all), sorted);
        for family in &all {
            let spec = FontSpec::parse(&family.name).unwrap();
            assert!(fonts.load(&spec).is_ok(), "{family:?}");
        }
        // every word anywhere in the name, regardless of case
        assert_eq!(
            names(&find_fonts(&mut fonts, "OBOT", false)),
            ["Roboto", "Roboto Mono"]
        );
        assert_eq!(
            names(&find_fonts(&mut fonts, " mono  rob ", false)),
            ["Roboto Mono"]
        );
        assert_eq!(
            names(&find_fonts(&mut fonts, "roboto comic", false)),
            [""; 0]
        );
    }

    #[test]
    fn fr_ext_13_built_in_only_where_the_name_leads_to_it() {
        let mut embedded = SystemFonts::from_paths(Vec::<PathBuf>::new()).with_embedded();
        let families = find_fonts(&mut embedded, "", false);
        assert_eq!(names(&families), ["Noto Emoji", "Roboto", "Roboto Mono"]);
        for family in &families {
            assert!(family.built_in, "{family:?}");
            let font = embedded.load(&FontSpec::parse(&family.name).unwrap());
            assert_eq!(font.unwrap().path, None, "{family:?}");
        }
        // Q-229 (5): installed fonts are chosen by name, one line each
        let mut installed = test_fonts().with_embedded();
        let families = find_fonts(&mut installed, "", false);
        assert_eq!(families, find_fonts(&mut test_fonts(), "", false));
        assert!(families.iter().all(|family| !family.built_in));
    }

    /// All test fonts in one family, as fontconfig lists the styles of a family.
    fn one_family() -> FamilyInfo {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let files = std::fs::read_dir(FONTS).unwrap();
        let mut paths: Vec<PathBuf> = files.map(|file| file.unwrap().path()).collect();
        // The order of the folder depends on the file system, and with it the closest face.
        paths.sort();
        for path in paths {
            if path.extension().is_some_and(|extension| extension == "ttf") {
                let family = fontique::FontInfoOverride {
                    family_name: Some("Family"),
                    ..Default::default()
                };
                let bytes = std::fs::read(path).unwrap();
                collection.register_fonts(bytes.into(), Some(family));
            }
        }
        collection.family_by_name("Family").unwrap()
    }

    #[test]
    fn fr_txt_03_name_of_a_face() {
        // Q-232: only the faces with the name itself, not the closest one of the family
        let info = one_family();
        let names = face_names(&info);
        for (name, weight, slant, file) in [
            ("Roboto Mono", 400, Slant::Normal, "RobotoMono-Regular"),
            ("Roboto Mono", 900, Slant::Normal, "RobotoMono-Bold"),
            ("Roboto Mono", 100, Slant::Italic, "RobotoMono-Italic"),
            ("Roboto", 600, Slant::Oblique, "Roboto-BoldItalic"),
            ("noto sans MATH", 700, Slant::Italic, "NotoSansMath-Regular"),
        ] {
            let (font, applied) =
                named_face(&info, &names, &normalize(name), slant, weight).unwrap();
            let bytes = std::fs::read(format!("{FONTS}/{file}.ttf")).unwrap();
            assert!(font.load(None).unwrap().as_ref() == bytes, "{name} {file}");
            assert_eq!(applied, weight);
        }
        assert!(named_face(&info, &names, "family", Slant::Normal, 400).is_none());
    }

    #[test]
    fn fr_ext_13_details_of_a_family_and_its_members() {
        // Q-236: a family has the weights of all faces, a member only those with its name
        let info = one_family();
        let details = |name: &str| installed_details(&info, &normalize(name), &mut HashMap::new());
        let all = details("Family");
        assert_eq!((all.weights.len(), all.italic), (5, true), "{all:?}");
        let math = details("Noto Sans Math");
        assert_eq!((math.weights, math.italic), (vec!["regular"], false));
        let mono = details("Roboto Mono");
        assert_eq!(
            (&mono.weights[..], mono.italic),
            (&["regular", "bold"][..], true)
        );
        assert_eq!(mono.monospaced, Some(true));
        // no face with this name: the closest one
        assert_eq!(details("Gone").weights, ["regular"]);
    }

    #[test]
    fn fr_ext_13_details_of_embedded_as_of_installed_fonts() {
        let embedded = SystemFonts::from_paths(Vec::<PathBuf>::new()).with_embedded();
        let [embedded, installed] = [embedded, test_fonts()].map(|mut fonts| {
            let mut found = find_fonts(&mut fonts, "roboto", false);
            found.extend(find_fonts(&mut fonts, "noto emoji", false));
            found
        });
        for (own, file) in embedded.into_iter().zip(installed) {
            assert!(file.details.path.is_some() && own.details.path.is_none());
            let file = FontDetails {
                path: None,
                ..file.details
            };
            assert_eq!(own.details, file, "{}", own.name);
        }
    }

    #[test]
    fn fr_ext_13_every_property_has_a_filter() {
        for font in find_fonts(&mut test_fonts().with_embedded(), "", true) {
            for name in font.properties() {
                assert!(
                    font_properties().contains(&name)
                        ^ crate::character_properties().contains(&name),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn fr_ext_13_weight_names() {
        assert_eq!(weight_names([(700, 700), (350, 350)]), ["light", "bold"]);
        assert_eq!(weight_names([(300, 520)]), ["light", "regular", "medium"]);
        assert_eq!(weight_names([(950, 950)]), ["black"]);
        assert_eq!(weight_names([]), [""; 0]);
    }

    #[test]
    fn fr_txt_03_weight_order() {
        let order = |wanted: u16| {
            let mut weights = [100, 300, 400, 500, 700, 900];
            weights.sort_by_key(|&has| weight_order(wanted, has));
            weights
        };
        assert_eq!(order(400), [400, 500, 300, 100, 700, 900]);
        assert_eq!(order(500), [500, 400, 300, 100, 700, 900]);
        assert_eq!(order(300), [300, 100, 400, 500, 700, 900]);
        assert_eq!(order(600), [700, 900, 500, 400, 300, 100]);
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
                for (named, name) in [
                    (NamedFont::text(value), name.to_owned()),
                    (
                        NamedFont::code(value),
                        name.replace("Roboto", "Roboto Mono"),
                    ),
                ] {
                    let named = named.unwrap();
                    let font = fonts.load(&named.spec).unwrap();
                    assert_eq!(font.path, None, "{value}");
                    let file = test_fonts().load(&FontSpec::parse(&name).unwrap()).unwrap();
                    assert!(font.bytes == file.bytes, "{value}");
                    assert_eq!(named.name, name);
                }
            }
        }
        // other values stay as they are, a file named auto is a file
        for value in ["Roboto:bold", "./auto", "Automobile", "auto code"] {
            let named = NamedFont::code(value).unwrap();
            assert_eq!(named, NamedFont::text(value).unwrap());
            assert_eq!(named.name, value);
            assert!(!matches!(named.spec, FontSpec::Embedded { .. }));
        }
        for named in [NamedFont::text("auto:fat"), NamedFont::code("auto:fat")] {
            assert_eq!(
                named.unwrap_err().to_string(),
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
