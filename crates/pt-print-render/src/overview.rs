// SPDX-License-Identifier: GPL-3.0-only
//! Pictures of `--list-symbols` and `--list-fonts` (FR-EXT-15, Q-231) and of the overview of the
//! built-in symbols (NFR-07): every entry in black dots as it prints.

use crate::embedded::{self, RobotoStyle};
use crate::font::{FontData, FontFamily, FontProvider, FontSpec};
use crate::text::{Face, TextBox, TextEngine};
use crate::{Bitmap, FontSize, Resolution, Symbol, escape_unicode};

/// Most entries in a picture.
pub const MAX_OVERVIEW_ENTRIES: usize = 300;

/// Largest width and height of a picture in px, as the length of the preview (FR-PRV-01).
pub const MAX_OVERVIEW_PX: u32 = 16_000;

/// Size of symbols and samples without `-s`.
const DEFAULT_SIZE: FontSize = FontSize::points(12);

/// Size of names, codes and notes, whatever `-s` says.
const CAPTION_SIZE: FontSize = FontSize::points(10);

/// White space around the picture, between two columns and between two rows in px.
const BORDER: i32 = 24;
const COLUMN_GAP: i32 = 36;
const ROW_GAP: i32 = 16;

/// Symbols per row of [`symbol_grid`], the size of their fields in dots and their font size.
const GRID_COLUMNS: u32 = 16;
const GRID_FIELD: (u32, u32) = (64, 72);
const GRID_SIZE: FontSize = FontSize::points(18);

/// Why there is no picture of a list (FR-EXT-15).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OverviewError {
    /// More than [`MAX_OVERVIEW_ENTRIES`].
    #[error(
        "too many entries for a picture: {0}, the maximum is {MAX_OVERVIEW_ENTRIES}; \
         add a word to the search"
    )]
    TooMany(usize),
    /// Larger than [`MAX_OVERVIEW_PX`].
    #[error(
        "the picture of {entries} entries is too large: {width} x {height} px, the maximum is \
         {MAX_OVERVIEW_PX} px; add a word to the search or use a smaller --font-size"
    )]
    TooLarge {
        /// Number of entries.
        entries: usize,
        /// Width in px.
        width: i32,
        /// Height in px.
        height: i32,
    },
}

/// A text in one face with the rectangle of its dots.
struct Cell {
    face: Option<Face>,
    text: String,
    size: FontSize,
    ink: TextBox,
}

/// Measures and draws the cells.
struct Painter {
    engine: TextEngine,
    resolution: Resolution,
    /// The embedded Roboto, the default font.
    roboto: Option<Face>,
}

impl Painter {
    fn new() -> Self {
        Self {
            engine: TextEngine::new(),
            resolution: Resolution::square(180),
            roboto: embedded::roboto_face(RobotoStyle::new(400.0, false)).cloned(),
        }
    }

    fn cell(&mut self, face: Option<Face>, text: &str, size: FontSize) -> Cell {
        let ink = face.as_ref().map_or_else(TextBox::default, |face| {
            self.engine.measure(face, text, size, self.resolution)
        });
        Cell {
            face,
            text: text.to_owned(),
            size,
            ink,
        }
    }

    fn roboto(&mut self, text: &str, size: FontSize) -> Cell {
        self.cell(self.roboto.clone(), text, size)
    }

    /// A name, code or note; all are as high as `Hg`, so that they stand on one line.
    fn caption(&mut self, text: &str) -> Cell {
        let height = self.roboto("Hg", CAPTION_SIZE).ink;
        let mut cell = self.roboto(text, CAPTION_SIZE);
        cell.ink.top = cell.ink.top.min(height.top);
        cell.ink.bottom = cell.ink.bottom.max(height.bottom);
        cell
    }

    /// Draws the dots of `cell` with their upper left corner at (`x`, `y`).
    fn draw(&mut self, cell: &Cell, bitmap: &mut Bitmap, x: i32, y: i32) {
        if let Some(face) = &cell.face {
            let origin = (x - cell.ink.left, y - cell.ink.top);
            self.engine.draw(
                face,
                bitmap,
                origin.0,
                origin.1,
                &cell.text,
                cell.size,
                self.resolution,
            );
        }
    }

    /// The rows below each other, their cells in columns; `centered`: the first column. Every cell
    /// stands in the middle of its row.
    fn table<const N: usize>(
        &mut self,
        rows: &[[Cell; N]],
        centered: bool,
    ) -> Result<Bitmap, OverviewError> {
        let mut widths = [0; N];
        for row in rows {
            for (width, cell) in widths.iter_mut().zip(row) {
                *width = cell.ink.width().max(*width);
            }
        }
        let caption = self.caption("").ink.height();
        let height_of = |row: &[Cell; N]| {
            let cells = row.iter().map(|cell| cell.ink.height());
            cells.fold(caption, i32::max) + ROW_GAP
        };
        let gaps = i32::try_from(N).unwrap_or(1) - 1;
        let width = 2 * BORDER + widths.iter().sum::<i32>() + gaps * COLUMN_GAP;
        let height = 2 * BORDER + rows.iter().map(height_of).sum::<i32>();
        let fits = |px: i32| u32::try_from(px).ok().filter(|&px| px <= MAX_OVERVIEW_PX);
        let (Some(columns), Some(lines)) = (fits(width), fits(height)) else {
            return Err(OverviewError::TooLarge {
                entries: rows.len(),
                width,
                height,
            });
        };
        let mut bitmap = Bitmap::new(columns, lines);
        let mut top = BORDER;
        for row in rows {
            let height = height_of(row);
            let mut left = BORDER;
            for (index, (cell, width)) in row.iter().zip(widths).enumerate() {
                let indent = if centered && index == 0 {
                    (width - cell.ink.width()) / 2
                } else {
                    0
                };
                let y = top + (height - cell.ink.height()) / 2;
                self.draw(cell, &mut bitmap, left + indent, y);
                left += width + COLUMN_GAP;
            }
            top += height;
        }
        Ok(bitmap)
    }
}

/// The size of symbols and samples: `-s`, automatic is 12 pt.
fn entry_size(size: FontSize) -> FontSize {
    if size.is_automatic() {
        DEFAULT_SIZE
    } else {
        size
    }
}

fn check_number(entries: usize) -> Result<(), OverviewError> {
    if entries > MAX_OVERVIEW_ENTRIES {
        return Err(OverviewError::TooMany(entries));
    }
    Ok(())
}

/// The picture of `--list-symbols`: every symbol as it prints with the default font in `size`, next
/// to it its code and name.
///
/// # Errors
/// [`OverviewError`] if there are too many symbols or the picture gets too large.
pub fn symbol_overview(symbols: &[Symbol], size: FontSize) -> Result<Bitmap, OverviewError> {
    check_number(symbols.len())?;
    let mut painter = Painter::new();
    let rows: Vec<[Cell; 3]> = symbols
        .iter()
        .map(|symbol| {
            [
                painter.roboto(&symbol.character.to_string(), entry_size(size)),
                painter.caption(&escape_unicode(symbol.character)),
                painter.caption(symbol.name),
            ]
        })
        .collect();
    painter.table(&rows, true)
}

/// The picture of `--list-fonts`: every name in the embedded Roboto, next to it `sample` in the font
/// itself in `size`, or a note if the font lacks a character of it. Characters are not taken from
/// other fonts.
///
/// # Errors
/// [`OverviewError`] if there are too many fonts or the picture gets too large.
pub fn font_overview(
    families: &[FontFamily],
    sample: &str,
    size: FontSize,
    fonts: &mut dyn FontProvider,
) -> Result<Bitmap, OverviewError> {
    check_number(families.len())?;
    let mut painter = Painter::new();
    let rows: Vec<[Cell; 2]> = families
        .iter()
        .map(|family| {
            let name = painter.caption(&family.name);
            let sample = match sample_face(&family.name, sample, fonts) {
                Ok(face) => painter.cell(Some(face), sample, entry_size(size)),
                Err(note) => painter.caption(&note),
            };
            [name, sample]
        })
        .collect();
    painter.table(&rows, false)
}

/// The face of `family` if it has all characters of `sample`, otherwise the note in its place.
fn sample_face(family: &str, sample: &str, fonts: &mut dyn FontProvider) -> Result<Face, String> {
    let load = |fonts: &mut dyn FontProvider| -> Option<FontData> {
        fonts.load(&FontSpec::parse(family).ok()?).ok()
    };
    let face = load(fonts)
        .and_then(Face::new)
        .ok_or("(cannot be loaded)")?
        .with_symbols(Vec::new());
    let missing = face.missing(sample).next();
    match missing {
        Some(character) => Err(format!("(no glyph for '{character}')")),
        None => Ok(face),
    }
}

/// The symbols in rows of 16 as they print with the default font in 18 pt, each in the middle of
/// its field: the pictures of `docs/symbols.md` (NFR-07). The few symbols wider than their field
/// are cut at both ends.
pub fn symbol_grid(symbols: &[Symbol]) -> Bitmap {
    let count = u32::try_from(symbols.len()).unwrap_or(u32::MAX);
    let (width, height) = GRID_FIELD;
    let mut grid = Bitmap::new(GRID_COLUMNS * width, count.div_ceil(GRID_COLUMNS) * height);
    let mut painter = Painter::new();
    for (index, symbol) in (0..).zip(symbols) {
        let cell = painter.roboto(&symbol.character.to_string(), GRID_SIZE);
        let mut field = Bitmap::new(width, height);
        let size = |px: u32| i32::try_from(px).unwrap_or(0);
        let x = size(width) / 2 - cell.ink.width() / 2;
        // rounded as a line in the middle of a tape
        let y = (size(height) - cell.ink.height()) / 2;
        painter.draw(&cell, &mut field, x, y);
        let (left, top) = (index % GRID_COLUMNS * width, index / GRID_COLUMNS * height);
        for x in 0..width {
            for y in 0..height {
                if field.get(x, y) {
                    grid.set(left + x, top + y, true);
                }
            }
        }
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_golden;
    use crate::{SystemFonts, find_fonts, find_symbols, symbol_groups};

    const SAMPLE: &str = "Example text Aa Bb 1234567890";

    fn test_fonts() -> SystemFonts {
        SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")])
    }

    fn family(name: &str) -> FontFamily {
        FontFamily {
            name: name.to_owned(),
            built_in: false,
        }
    }

    #[test]
    fn fr_ext_15_symbols() {
        let locks = find_symbols("lock");
        let picture = symbol_overview(&locks, FontSize::AUTOMATIC).unwrap();
        assert_golden("fr-ext-15-symbols", &picture);
        // Q-231 (5): 12 pt without -s; the captions keep their size
        assert_eq!(symbol_overview(&locks, FontSize::points(12)), Ok(picture));
        let large = symbol_overview(&locks, FontSize::points(20)).unwrap();
        assert_golden("fr-ext-15-symbols-20pt", &large);
    }

    #[test]
    fn fr_ext_15_fonts() {
        let mut fonts = test_fonts();
        let mut families = find_fonts(&mut fonts, "roboto");
        // symbols only, and a family that cannot be loaded
        families.extend([family("Noto Sans Symbols 2"), family("Gone")]);
        let picture = font_overview(&families, SAMPLE, FontSize::AUTOMATIC, &mut fonts).unwrap();
        assert_golden("fr-ext-15-fonts", &picture);
    }

    #[test]
    fn fr_ext_15_no_characters_of_other_fonts() {
        let mut fonts = test_fonts();
        // Roboto Mono lacks both, a label would take them from embedded fonts
        for (sample, character) in [("Akku \u{1f50b}", '\u{1f50b}'), ("H\u{2082}O", '\u{2082}')] {
            assert_eq!(
                sample_face("Roboto Mono", sample, &mut fonts).unwrap_err(),
                format!("(no glyph for '{character}')")
            );
        }
        assert!(sample_face("Roboto Mono", "Rack 3", &mut fonts).is_ok());
    }

    #[test]
    fn fr_ext_15_limits() {
        let all: Vec<Symbol> = symbol_groups()
            .iter()
            .flat_map(|group| group.symbols.iter().copied())
            .collect();
        let size = FontSize::AUTOMATIC;
        assert!(symbol_overview(&all[..MAX_OVERVIEW_ENTRIES], size).is_ok());
        assert_eq!(
            symbol_overview(&all[..=MAX_OVERVIEW_ENTRIES], size),
            Err(OverviewError::TooMany(301))
        );
        // Q-231 (10): the size counts too
        let error = symbol_overview(&all[..200], FontSize::MAX).unwrap_err();
        assert!(
            matches!(error, OverviewError::TooLarge { entries: 200, height, .. } if height > 16_000),
            "{error}"
        );
        // a long sample
        let families = [family("Roboto")];
        let error = font_overview(
            &families,
            &"W".repeat(400),
            FontSize::MAX,
            &mut test_fonts(),
        );
        assert!(
            matches!(error, Err(OverviewError::TooLarge { width, .. }) if width > 16_000),
            "{error:?}"
        );
        // every group fits (Q-231 (2))
        for group in symbol_groups() {
            assert!(
                symbol_overview(&group.symbols, size).is_ok(),
                "{}",
                group.name
            );
        }
    }
}
