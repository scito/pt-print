// SPDX-License-Identifier: GPL-3.0-only
//! Pictures of `--list-symbols` and `--list-fonts` (FR-EXT-15, Q-231) and of the overview of the
//! built-in symbols (NFR-07): every entry in black dots as it prints.

use crate::embedded::{self, RobotoStyle};
use crate::font::{FontData, FontFamily, FontProvider, FontSpec};
use crate::font_details::FontGroup;
use crate::text::{Face, TextBox, TextEngine};
use crate::{Bitmap, FontSize, Resolution, Symbol, SymbolGroup, escape_unicode};

/// Most symbols in a picture with one symbol per row.
pub const MAX_OVERVIEW_ENTRIES: usize = 300;

/// Largest width and height of a picture in px, as the length of the preview (FR-PRV-01).
pub const MAX_OVERVIEW_PX: u32 = 16_000;

/// Size of symbols and samples without `-s`.
const DEFAULT_SIZE: FontSize = FontSize::points(11);

/// Size of codes, notes and the names of symbols, whatever `-s` says.
const CAPTION_SIZE: FontSize = FontSize::points(10);

/// White space around the picture, between two columns and between two rows in px.
const BORDER: i32 = 24;
const COLUMN_GAP: i32 = 36;
const ROW_GAP: i32 = 16;

/// White space between two entries next to each other and above the title of a group in px.
const ENTRY_GAP: i32 = 72;
const GROUP_GAP: i32 = 32;

/// Size of the titles of groups.
const TITLE_SIZE: FontSize = FontSize::points(14);

/// Step in px when searching for the best width of a picture with groups.
const WIDTH_STEP: usize = 50;

/// Symbols per row of [`symbol_grid`], the size of their fields in dots and their font size.
const GRID_COLUMNS: u32 = 16;
const GRID_FIELD: (u32, u32) = (64, 72);
const GRID_SIZE: FontSize = FontSize::points(18);

/// Why there is no picture of a list (FR-EXT-15).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OverviewError {
    /// More than `MAX_OVERVIEW_ENTRIES`.
    #[error(
        "too many entries for a picture: {0}, the maximum is {MAX_OVERVIEW_ENTRIES}; \
         add a word to the search"
    )]
    TooMany(usize),
    /// Larger than `MAX_OVERVIEW_PX`.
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
    /// `None` for a cell without dots, e.g. an empty name.
    ink: Option<TextBox>,
}

impl Cell {
    fn width(&self) -> i32 {
        self.ink.map_or(0, |ink| ink.width())
    }

    fn height(&self) -> i32 {
        self.ink.map_or(0, |ink| ink.height())
    }
}

/// A group of entries below a title, in as many columns of entries as fit into the picture.
struct Block<const N: usize> {
    title: Cell,
    rows: Vec<[Cell; N]>,
    /// Widths of the cells of an entry.
    widths: [i32; N],
    /// Height of every row, with the gap below it.
    row_height: i32,
}

impl<const N: usize> Block<N> {
    fn entry_width(&self) -> i32 {
        let gaps = i32::try_from(N).unwrap_or(1) - 1;
        self.widths.iter().sum::<i32>() + gaps * COLUMN_GAP
    }

    /// Number of columns of entries and of rows in `width`.
    fn grid(&self, width: i32) -> (usize, usize) {
        let columns = (width + ENTRY_GAP) / (self.entry_width() + ENTRY_GAP);
        let columns = usize::try_from(columns)
            .unwrap_or(1)
            .clamp(1, self.rows.len().max(1));
        (columns, self.rows.len().div_ceil(columns))
    }

    /// Width and height in `width`, with the title and the gaps around it.
    fn extent(&self, width: i32) -> (i32, i32) {
        let (columns, rows) = self.grid(width);
        let number = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let entries = number(columns) * (self.entry_width() + ENTRY_GAP) - ENTRY_GAP;
        let height = self.title_height() + number(rows) * self.row_height;
        (entries.max(self.title.width()), height)
    }

    fn title_height(&self) -> i32 {
        GROUP_GAP + self.title.height() + ROW_GAP
    }
}

/// The size of a picture with `blocks` below each other, without its border: the most square one.
fn best_extent<const N: usize>(blocks: &[Block<N>]) -> (i32, i32) {
    let extent = |width: i32| {
        blocks.iter().fold((0, 0), |(widest, height), block| {
            let (w, h) = block.extent(width);
            (w.max(widest), height + h)
        })
    };
    let narrowest = extent(0);
    let limit = narrowest.1.max(narrowest.0);
    (narrowest.0..=limit)
        .step_by(WIDTH_STEP)
        .map(extent)
        .min_by_key(|&(width, height)| width.max(height))
        .unwrap_or(narrowest)
}

/// An empty picture of this size with its border.
///
/// # Errors
/// [`OverviewError::TooLarge`]
fn canvas(entries: usize, width: i32, height: i32) -> Result<Bitmap, OverviewError> {
    let (width, height) = (width + 2 * BORDER, height + 2 * BORDER);
    let fits = |px: i32| u32::try_from(px).ok().filter(|&px| px <= MAX_OVERVIEW_PX);
    match (fits(width), fits(height)) {
        (Some(columns), Some(lines)) => Ok(Bitmap::new(columns, lines)),
        _ => Err(OverviewError::TooLarge {
            entries,
            width,
            height,
        }),
    }
}

/// The width of every column of `rows`.
fn column_widths<const N: usize>(rows: &[[Cell; N]]) -> [i32; N] {
    let mut widths = [0; N];
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = cell.width().max(*width);
        }
    }
    widths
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
        let ink = face
            .as_ref()
            .and_then(|face| self.engine.measure(face, text, size, self.resolution));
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

    /// A name, code or note in the size of captions.
    fn caption(&mut self, text: &str) -> Cell {
        self.line(text, CAPTION_SIZE)
    }

    /// A text in Roboto; all are as high as `Hg`, so that they stand on one line.
    fn line(&mut self, text: &str, size: FontSize) -> Cell {
        let height = self.roboto("Hg", size).ink;
        let mut cell = self.roboto(text, size);
        cell.ink = height.map(|height| {
            let (left, right) = cell.ink.map_or((0, 0), |ink| (ink.left, ink.right));
            let top = cell.ink.map_or(0, |ink| ink.top).min(height.top);
            let bottom = cell.ink.map_or(0, |ink| ink.bottom).max(height.bottom);
            TextBox {
                left,
                top,
                right,
                bottom,
            }
        });
        cell
    }

    /// Draws the dots of `cell` with their upper left corner at (`x`, `y`).
    fn draw(&mut self, cell: &Cell, bitmap: &mut Bitmap, x: i32, y: i32) {
        if let (Some(face), Some(ink)) = (&cell.face, cell.ink) {
            let origin = (x - ink.left, y - ink.top);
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
        let widths = column_widths(rows);
        let caption = self.caption("").height();
        let gaps = i32::try_from(N).unwrap_or(1) - 1;
        let width = widths.iter().sum::<i32>() + gaps * COLUMN_GAP;
        let height = rows.iter().map(|row| row_height(row, caption)).sum();
        let mut bitmap = canvas(rows.len(), width, height)?;
        let mut top = BORDER;
        for row in rows {
            let height = row_height(row, caption);
            self.row(row, widths, centered, &mut bitmap, (BORDER, top, height));
            top += height;
        }
        Ok(bitmap)
    }

    /// Draws the cells of an entry at (left, top) in a row of this height.
    fn row<const N: usize>(
        &mut self,
        row: &[Cell; N],
        widths: [i32; N],
        centered: bool,
        bitmap: &mut Bitmap,
        (mut left, top, height): (i32, i32, i32),
    ) {
        for (index, (cell, width)) in row.iter().zip(widths).enumerate() {
            let indent = if centered && index == 0 {
                (width - cell.width()) / 2
            } else {
                0
            };
            let y = top + (height - cell.height()) / 2;
            self.draw(cell, bitmap, left + indent, y);
            left += width + COLUMN_GAP;
        }
    }

    /// The groups with their titles below each other, the entries of each in several columns, one
    /// column after the other; the picture is about as wide as high. `centered` as in `table`.
    fn blocks<const N: usize>(
        &mut self,
        groups: Vec<(&str, Vec<[Cell; N]>)>,
        centered: bool,
    ) -> Result<Bitmap, OverviewError> {
        let caption = self.caption("").height();
        let blocks: Vec<Block<N>> = groups
            .into_iter()
            .map(|(title, rows)| Block {
                title: self.title(title),
                widths: column_widths(&rows),
                row_height: rows
                    .iter()
                    .map(|row| row_height(row, caption))
                    .fold(0, i32::max),
                rows,
            })
            .collect();
        let (width, height) = best_extent(&blocks);
        let entries = blocks.iter().map(|block| block.rows.len()).sum();
        let mut bitmap = canvas(entries, width, height)?;
        let mut top = BORDER;
        for block in &blocks {
            self.draw(&block.title, &mut bitmap, BORDER, top + GROUP_GAP);
            let (_, rows) = block.grid(width);
            let first = top + block.title_height();
            let mut left = BORDER;
            for column in block.rows.chunks(rows.max(1)) {
                let mut y = first;
                for row in column {
                    let place = (left, y, block.row_height);
                    self.row(row, block.widths, centered, &mut bitmap, place);
                    y += block.row_height;
                }
                left += block.entry_width() + ENTRY_GAP;
            }
            top += block.extent(width).1;
        }
        Ok(bitmap)
    }

    /// The title of a group in bold.
    fn title(&mut self, text: &str) -> Cell {
        let bold = embedded::roboto_face(RobotoStyle::new(700.0, false)).cloned();
        self.cell(bold, text, TITLE_SIZE)
    }

    /// A symbol as it prints with the default font in `size`, its code and its name.
    fn symbol(&mut self, symbol: &Symbol, size: FontSize) -> [Cell; 3] {
        [
            self.roboto(&symbol.character.to_string(), entry_size(size)),
            self.caption(&escape_unicode(symbol.character)),
            self.caption(symbol.name),
        ]
    }
}

/// The height of a row with the gap below it, at least that of a caption.
fn row_height<const N: usize>(row: &[Cell; N], caption: i32) -> i32 {
    let cells = row.iter().map(Cell::height);
    cells.fold(caption, i32::max) + ROW_GAP
}

/// The size of symbols and samples: `-s`, automatic is 11 pt.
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
        .map(|symbol| painter.symbol(symbol, size))
        .collect();
    painter.table(&rows, true)
}

/// The picture of `--list-symbols --force`: the symbols of all `groups` as in [`symbol_overview`],
/// below the names of their groups, in several columns (FR-EXT-15, Q-235).
///
/// # Errors
/// [`OverviewError::TooLarge`] if the picture gets too large; the number of symbols is not limited.
pub fn symbol_group_overview(
    groups: &[SymbolGroup],
    size: FontSize,
) -> Result<Bitmap, OverviewError> {
    let mut painter = Painter::new();
    let groups = groups
        .iter()
        .map(|group| {
            let symbols = group.symbols.iter();
            let rows = symbols.map(|symbol| painter.symbol(symbol, size)).collect();
            (group.name, rows)
        })
        .collect();
    painter.blocks(groups, true)
}

/// The picture of `--list-fonts`: for every font its text of `sample` in the font itself, or a note
/// if the font lacks a character of it, then its name in the embedded Roboto, both in `size`, below
/// the names of the groups in several columns (Q-236). Characters are not taken from other fonts.
///
/// # Errors
/// [`OverviewError::TooLarge`] if the picture gets too large; the number of fonts is not limited.
pub fn font_overview(
    families: &[FontFamily],
    sample: &dyn Fn(&FontFamily) -> String,
    size: FontSize,
    fonts: &mut dyn FontProvider,
) -> Result<Bitmap, OverviewError> {
    let mut painter = Painter::new();
    let mut groups = Vec::new();
    for group in FontGroup::ALL {
        let members = families.iter().filter(|font| font.details.group == group);
        let rows: Vec<[Cell; 2]> = members
            .map(|font| {
                let sample = sample(font);
                let text = match sample_face(&font.name, &sample, fonts) {
                    Ok(face) => painter.cell(Some(face), &sample, entry_size(size)),
                    Err(note) => painter.caption(&note),
                };
                [text, painter.line(&font.name, entry_size(size))]
            })
            .collect();
        if !rows.is_empty() {
            groups.push((group.name(), rows));
        }
    }
    painter.blocks(groups, false)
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
        let x = size(width) / 2 - cell.width() / 2;
        // rounded as a line in the middle of a tape
        let y = (size(height) - cell.height()) / 2;
        painter.draw(&cell, &mut field, x, y);
        let (left, top) = (index % GRID_COLUMNS * width, index / GRID_COLUMNS * height);
        grid.draw(&field, left, top);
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
            details: crate::font_details::FontDetails::read(&[], 0),
        }
    }

    #[test]
    fn fr_ext_15_symbols() {
        let locks = find_symbols("lock");
        let picture = symbol_overview(&locks, FontSize::AUTOMATIC).unwrap();
        assert_golden("fr-ext-15-symbols", &picture);
        // Q-235: 11 pt without -s; the captions keep their size
        assert_eq!(symbol_overview(&locks, FontSize::points(11)), Ok(picture));
        let large = symbol_overview(&locks, FontSize::points(20)).unwrap();
        assert_golden("fr-ext-15-symbols-20pt", &large);
    }

    #[test]
    fn fr_ext_15_symbols_by_group() {
        // Q-235: titles and several columns
        let groups = &symbol_groups()[..3];
        let picture = symbol_group_overview(groups, FontSize::AUTOMATIC).unwrap();
        assert_golden("fr-ext-15-symbol-groups", &picture);
        let (width, height) = (picture.width(), picture.height());
        assert!(
            width < 2 * height && height < 2 * width,
            "{width} x {height}"
        );
        assert!(symbol_group_overview(&[], FontSize::AUTOMATIC).is_ok());
    }

    #[test]
    fn fr_ext_15_all_symbols_fit() {
        let all = symbol_groups();
        for (size, fits) in [(FontSize::AUTOMATIC, true), (FontSize::MAX, false)] {
            match symbol_group_overview(all, size) {
                Ok(picture) => assert!(fits && picture.width() <= MAX_OVERVIEW_PX),
                Err(error) => assert!(
                    !fits && matches!(error, OverviewError::TooLarge { entries: 2338, .. }),
                    "{error}"
                ),
            }
        }
    }

    #[test]
    fn fr_ext_15_fonts() {
        let mut fonts = test_fonts();
        // symbols only, and a family that cannot be loaded
        let mut families = find_fonts(&mut fonts, "", false);
        families.push(family("Gone"));
        let sample = |_: &FontFamily| SAMPLE.to_owned();
        let picture = font_overview(&families, &sample, FontSize::AUTOMATIC, &mut fonts).unwrap();
        assert_golden("fr-ext-15-fonts", &picture);
        // Q-236: the names are as large as the text
        let large = font_overview(&families, &sample, FontSize::points(20), &mut fonts).unwrap();
        assert_golden("fr-ext-15-fonts-20pt", &large);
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
            &|_| "W".repeat(400),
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
