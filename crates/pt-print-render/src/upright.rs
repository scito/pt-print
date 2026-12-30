// SPDX-License-Identifier: GPL-3.0-only
//! `--vertical` (FR-LAY-09, M12.4, Q-155): upright letters one below the other along the tape,
//! every line of the block a column. The rows of letters are placed along the label as
//! FR-TXT-07 places lines across the tape; the upright block is then turned by `--angle`.

use std::rc::Rc;

use swash::text::{ClusterBreak, Codepoint};

use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError};
use crate::font_size::FontSize;
use crate::line::{self, Line, LineFont};
use crate::max_len::{self, Limit};
use crate::numeric::{extent, round_i64};
use crate::resolution::Resolution;
use crate::rotate::fit_rows;
use crate::settings::{FontSettings, JobSettings};
use crate::size_search::{self, smaller};
use crate::text::{Align, Ligatures, MEASURE_SUFFIX, Rendered, TextBox, TextError};
use crate::vertical::{
    self, Angle, LineBox, LineDistribution, LineInk, LineSpace, Measures, Problems, VAlign,
};

/// A column: the letters of one line of the block.
struct Column<'a> {
    line: &'a Line,
    font: LineFont,
    letters: Vec<String>,
    /// Twice the row of its first letter; odd with `-a center` and an odd difference to the
    /// longest column, which then stands half a row off the others.
    start: usize,
}

/// A letter in the upright block: its ink relative to the origin (`x`, `baseline`).
struct Letter {
    column: usize,
    index: usize,
    /// `None` for a space.
    ink: Option<TextBox>,
    x: i64,
    baseline: i64,
}

/// The upright block at one font size. `top..bottom` are its first and last rows along the
/// label: the ink, or exactly the length over which the rows are spread.
struct Layout {
    letters: Vec<Letter>,
    width: i64,
    top: i64,
    bottom: i64,
}

impl Layout {
    fn length(&self) -> i64 {
        self.bottom - self.top
    }

    fn has_ink(&self) -> bool {
        self.letters.iter().any(|letter| letter.ink.is_some())
    }
}

/// The ink of the letters of a column at one font size.
struct Inked<'a> {
    column: &'a Column<'a>,
    inks: Vec<Option<TextBox>>,
}

/// A letter drawn on its own, with the place of its first dot in the block.
struct Drawn {
    column: usize,
    index: usize,
    left: i64,
    top: i64,
    dots: Bitmap,
}

/// What stays the same at every font size.
struct Block<'a> {
    columns: Vec<Column<'a>>,
    /// Number of rows: the letters of the longest column.
    rows: usize,
    /// `--vmargin` excluded: the space across the tape in px.
    space: i64,
    /// `--max-length` or `--fixed-length`.
    limit: Option<Limit>,
    /// `evenly` and `between` spread the rows over `--fixed-length` (Q-155).
    spread: bool,
    /// The options that place the rows; `--valign` acts across the tape instead.
    settings: JobSettings,
    resolution: Resolution,
}

/// The letters of `line`: combining characters, joined emoji, flags and the parts of a Hangul
/// syllable stay with their base character.
fn letters(line: &str) -> Vec<String> {
    let mut letters: Vec<String> = Vec::new();
    let mut previous = ClusterBreak::XX;
    // a flag is a pair of regional indicators
    let mut half_flag = false;
    for char in line.chars() {
        let class = char.cluster_break();
        let flag = class == ClusterBreak::RI && half_flag;
        let joined =
            flag || matches!(
                class,
                ClusterBreak::EX | ClusterBreak::SM | ClusterBreak::ZWJ
            ) || (previous == ClusterBreak::ZWJ && char.is_extended_pictographic())
                || matches!(
                    (previous, class),
                    (
                        ClusterBreak::L,
                        ClusterBreak::L | ClusterBreak::V | ClusterBreak::LV | ClusterBreak::LVT
                    ) | (
                        ClusterBreak::LV | ClusterBreak::V,
                        ClusterBreak::V | ClusterBreak::T
                    ) | (ClusterBreak::LVT | ClusterBreak::T, ClusterBreak::T)
                );
        half_flag = class == ClusterBreak::RI && !flag;
        previous = class;
        match letters.last_mut() {
            Some(letter) if joined => letter.push(char),
            _ => letters.push(char.to_string()),
        }
    }
    letters
}

/// The columns of `lines` in their fonts, the shorter ones placed along the longest one by `align`,
/// and the number of rows.
fn columns<'a>(
    lines: impl Iterator<Item = (&'a Line, LineFont)>,
    align: Align,
) -> (Vec<Column<'a>>, usize) {
    let mut columns: Vec<Column> = lines
        .map(|(line, font)| Column {
            line,
            font,
            letters: letters(&line.text),
            start: 0,
        })
        .collect();
    let rows = columns.iter().map(|column| column.letters.len()).max();
    let rows = rows.unwrap_or(0);
    for column in &mut columns {
        let missing = rows - column.letters.len();
        column.start = match align {
            Align::Left => 0,
            Align::Center => missing,
            Align::Right => 2 * missing,
        };
    }
    (columns, rows)
}

impl Block<'_> {
    /// The fonts of the columns.
    fn fonts(&self) -> Vec<Rc<FontSettings>> {
        let font = |column: &Column| Rc::clone(&column.font.settings);
        self.columns.iter().map(font).collect()
    }

    /// Lays the block out at `size`, the rows spread over the length if [`spread`](Self::spread).
    fn layout(&self, context: &mut Context<'_>, size: FontSize, extra: &str) -> Layout {
        let length = self.limit_px().filter(|_| self.spread);
        let Some(length) = length else {
            return self.layout_over(context, size, extra, None);
        };
        let mut layout = self.layout_over(context, size, extra, Some(length));
        // ink beyond the ends of the boxes (--vbox font, cap): spread over less
        let excess = layout.length() - length;
        if excess > 0 {
            layout = self.layout_over(context, size, extra, Some(length - excess));
        }
        if layout.length() <= length {
            // the whole length, the block moved inwards if its ink lies beyond an end
            layout.top = 0.min(layout.top).max(layout.bottom - length);
            layout.bottom = layout.top + length;
        }
        layout
    }

    /// The layout at `size` with the rows spread over `spread` px, otherwise exactly P apart.
    fn layout_over(
        &self,
        context: &mut Context<'_>,
        size: FontSize,
        extra: &str,
        spread: Option<i64>,
    ) -> Layout {
        let across = self.resolution.across;
        let inked: Vec<Inked> = self
            .columns
            .iter()
            .map(|column| {
                let LineFont { settings, face } = &column.font;
                let size = settings.size_at(size);
                let measure =
                    |letter: &String| context.engine.measure(face, letter, size, self.resolution);
                Inked {
                    column,
                    inks: column.letters.iter().map(measure).collect(),
                }
            })
            .collect();
        let baselines = self.baselines(context, size, extra, &inked, spread);
        let gap = match self.settings.column_gap {
            Some(gap) => i64::from(gap.to_px(across)),
            None => half(line::largest(&self.fonts(), size), across),
        };
        let mut placed = Vec::new();
        let mut x = 0;
        for (number, Inked { column, inks }) in inked.iter().enumerate() {
            if number > 0 {
                x += gap;
            }
            let width = inks.iter().flatten().map(TextBox::width).max().unwrap_or(0);
            for (index, ink) in inks.iter().enumerate() {
                placed.push(Letter {
                    column: number,
                    index,
                    ink: *ink,
                    x: x + ink.map_or(0, |ink| i64::from((width - ink.width()) / 2 - ink.left)),
                    baseline: at(&baselines, column.start + 2 * index),
                });
            }
            x += i64::from(width);
        }
        let inked = || placed.iter().filter_map(|l| Some((l.baseline, l.ink?)));
        let top = inked().map(|(line, ink)| line + i64::from(ink.top)).min();
        let bottom = inked()
            .map(|(line, ink)| line + i64::from(ink.bottom))
            .max();
        Layout {
            // without ink the gaps do not count (Q-251)
            width: inked().next().map_or(0, |_| x),
            letters: placed,
            top: top.unwrap_or(0),
            bottom: bottom.unwrap_or(0),
        }
    }

    /// The baselines of the rows along the label (FR-TXT-07).
    fn baselines(
        &self,
        context: &mut Context<'_>,
        size: FontSize,
        extra: &str,
        columns: &[Inked<'_>],
        spread: Option<i64>,
    ) -> Vec<i64> {
        let suffix = format!("{MEASURE_SUFFIX}{}", self.settings.measuring_extra(extra));
        // columns in different fonts or sizes share the rows (Q-214)
        let mut font_measures: Option<Measures> = None;
        let mut suffix_ink = None;
        line::by_font(&self.fonts(), |same| {
            let LineFont { settings, face } = &self.columns[same[0]].font;
            let size = settings.size_at(size);
            let ink = context.engine.measure(face, &suffix, size, self.resolution);
            suffix_ink = TextBox::join(suffix_ink, ink);
            let next = context.engine.font_measures(face, size, self.resolution);
            font_measures = Some(font_measures.map_or(next, |others| others.beside(next)));
        });
        // the ink of the letters on each row, those between two rows apart
        let mut on_row: Vec<Vec<TextBox>> = vec![Vec::new(); self.rows];
        let mut texts: Vec<(i64, i64)> = Vec::new();
        let edges = |ink: &TextBox| TextBox::rows(Some(*ink));
        let (suffix_top, suffix_bottom) = TextBox::rows(suffix_ink);
        for Inked { column, inks } in columns {
            let inked = inks.iter().enumerate();
            for (index, ink) in inked.filter_map(|(index, ink)| Some((index, ink.as_ref()?))) {
                let position = column.start + 2 * index;
                if position % 2 == 0
                    && let Some(row) = on_row.get_mut(position / 2)
                {
                    row.push(*ink);
                } else {
                    let (top, bottom) = edges(ink);
                    texts.push((top.min(suffix_top), bottom.max(suffix_bottom)));
                }
            }
        }
        let rows: Vec<(i64, i64)> = on_row
            .iter()
            .map(|row| {
                let top = row.iter().map(|ink| edges(ink).0).min().unwrap_or(0);
                (top, row.iter().map(|ink| edges(ink).1).max().unwrap_or(0))
            })
            .collect();
        let union = |row: &(i64, i64)| (row.0.min(suffix_top), row.1.max(suffix_bottom));
        texts.extend(rows.iter().map(union));
        let measures = font_measures
            .unwrap_or_default()
            .with_measuring_texts(texts);
        self.place(&rows, &measures, spread)
    }

    /// The baselines of rows with the ink `rows`, from a block starting at 0.
    fn place(&self, rows: &[(i64, i64)], measures: &Measures, spread: Option<i64>) -> Vec<i64> {
        let settings = &self.settings;
        let highest = rows.iter().map(|row| row.1 - row.0).max().unwrap_or(0);
        let edges = settings.box_edges(measures);
        let line_box = LineBox {
            height: edges.map_or(highest, |(top, bottom)| bottom - top),
            edges,
        };
        let inks: Vec<LineInk> = rows
            .iter()
            .map(|&(top, bottom)| match edges {
                None => LineInk::ink(top, bottom, bottom - measures.z_bottom, highest),
                Some((box_top, _)) => LineInk {
                    top,
                    bottom,
                    box_top,
                },
            })
            .collect();
        // the rows exactly P apart; free space only if they are spread over --fixed-length
        let pitch = settings.minimum(measures, measures, self.resolution.across);
        let gaps = i64::try_from(rows.len().saturating_sub(1)).unwrap_or(0);
        let block = gaps * pitch + line_box.height;
        let space = LineSpace {
            print_width: block.max(spread.unwrap_or(0)),
            boxes: vec![line_box; rows.len()],
            explicit: Some(vec![pitch; rows.len()]),
            stack: vec![pitch; rows.len()],
        };
        // The limits along the label are checked with the ink; a frame that is too small only
        // moves the whole block.
        let unused = TextError::FontSizeNotFound;
        vertical::place_with(settings, &inks, &space, unused, &mut Problems::new(true))
            .map_or_else(|_| Vec::new(), |placement| placement.baselines)
    }

    /// The limit in px at the dpi across the tape.
    fn limit_px(&self) -> Option<i64> {
        let px = |limit: Limit| i64::from(limit.to_px(self.resolution.along));
        self.limit.map(px)
    }

    fn fits(&self, layout: &Layout) -> bool {
        layout.width <= self.space && self.fits_along(layout)
    }

    fn fits_along(&self, layout: &Layout) -> bool {
        let limit = self.limit_px();
        limit.is_none_or(|length| layout.length() <= length)
    }

    /// The largest size of the search grid (FR-TXT-04, FR-LAY-03) at which the block fits, found
    /// by bisection, as large sizes are slow to measure; `None` if the smallest one does not fit.
    fn search(&self, context: &mut Context<'_>, extra: &str) -> Option<FontSize> {
        let fits = |size| self.fits(&self.layout(context, size, extra));
        let max = FontSize::centi_points(u32::MAX / 2);
        let max = self.settings.max_font_size.unwrap_or(max);
        size_search::by_bisection(self.settings.min_size(), max, fits)
    }

    /// Draws the letters into an image of the whole block; letters of a column with a common dot
    /// are reported to `problems`.
    fn draw(
        &self,
        context: &mut Context<'_>,
        layout: &Layout,
        size: FontSize,
        problems: &mut Problems,
    ) -> Result<Bitmap, TextError> {
        let width = extent(layout.width);
        let mut bitmap = Bitmap::new(width, extent(layout.length()));
        // the letters below a letter that may reach up to it: all later ones of its column
        let mut drawn: Vec<Drawn> = Vec::new();
        for letter in &layout.letters {
            let column = &self.columns[letter.column];
            let (Some(text), Some(ink)) = (column.letters.get(letter.index), letter.ink) else {
                continue;
            };
            let LineFont { settings, face } = &column.font;
            let mut dots = Bitmap::new(extent(ink.width()), extent(ink.height()));
            context.engine.draw(
                face,
                &mut dots,
                -ink.left,
                -ink.top,
                text,
                settings.size_at(size),
                self.resolution,
            );
            let next = Drawn {
                column: letter.column,
                index: letter.index,
                left: letter.x + i64::from(ink.left),
                top: letter.baseline + i64::from(ink.top) - layout.top,
                dots,
            };
            for other in &drawn {
                if other.column == next.column && common_dot(&next, other) {
                    problems.report(TextError::LettersOverlap {
                        line: column.line.text.clone(),
                        first: other.index + 1,
                        second: next.index + 1,
                    })?;
                }
            }
            bitmap.draw(&next.dots, next.left, next.top);
            drawn.push(next);
        }
        Ok(bitmap)
    }
}

/// Half of `size` in px, rounded: the default of `--column-gap` (Q-155).
fn half(size: FontSize, dpi: u32) -> i64 {
    round_i64(size.to_px(dpi) / 2.0)
}

/// The baseline at twice the row `position`; between two rows their middle.
fn at(baselines: &[i64], position: usize) -> i64 {
    let row = |row: usize| baselines.get(row).copied().unwrap_or(0);
    if position.is_multiple_of(2) {
        row(position / 2)
    } else {
        i64::midpoint(row(position / 2), row(position / 2 + 1))
    }
}

/// Whether a dot is black in both letters.
fn common_dot(a: &Drawn, b: &Drawn) -> bool {
    let black = |x: i64, y: i64| match (u32::try_from(x), u32::try_from(y)) {
        (Ok(x), Ok(y)) => b.dots.get(x, y),
        _ => false,
    };
    let bottom = |letter: &Drawn| letter.top + i64::from(letter.dots.height());
    if a.top >= bottom(b) || b.top >= bottom(a) {
        return false;
    }
    let (right, down) = (a.left - b.left, a.top - b.top);
    a.dots
        .black()
        .any(|(x, y)| black(i64::from(x) + right, i64::from(y) + down))
}

/// Renders a text block with upright letters along the tape (FR-LAY-09). `style.print_width` is
/// the space between the `--vmargin` margins.
///
/// # Errors
/// [`TextError::FontSizeNotFound`] if the columns do not fit across the tape even at
/// `--min-font-size`, [`TextError::TooLarge`] for that with `--font-size`,
/// [`TextError::TooLong`] if the block is longer than the length, [`TextError::LettersOverlap`];
/// the last three are warnings with `-f` (FR-CLI-14).
pub(crate) fn render_upright(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
) -> Result<Rendered, RenderError> {
    let mut fonts = Vec::with_capacity(lines.len());
    for line in lines {
        fonts.push(context.line_font(&line.font, Ligatures::Standard)?);
    }
    // rendered at the dpi across the tape and stretched after turning, like images (FR-PRN-07)
    let resolution = Resolution::square(style.resolution.across);
    let limit = Limit::of(&style.settings);
    let fixed = limit.filter(|limit| limit.fixed);
    let (columns, rows) = columns(lines.iter().zip(fonts), style.align());
    let block = Block {
        columns,
        rows,
        space: i64::from(style.print_width),
        limit,
        spread: fixed.is_some()
            && matches!(
                style.settings.distribution,
                LineDistribution::Evenly | LineDistribution::Between
            ),
        settings: JobSettings {
            valign: VAlign::Center,
            ..style.settings.clone()
        },
        resolution,
    };
    let Rendered { bitmap, size } = render_block(context, &block, lines, style)?;
    let bitmap = match fixed {
        Some(limit) => fit_rows(&bitmap, limit.to_px(resolution.along), along(style.align())),
        None => bitmap,
    };
    let turned = if style.settings.angle == Angle::ThreeQuarters {
        bitmap.rotate_clockwise()
    } else {
        bitmap.rotate_counterclockwise()
    };
    let label = fit_rows(&turned, style.print_width, style.settings.valign)
        .stretch_along(style.resolution.stretch());
    let bitmap = match fixed {
        // exactly the length along the tape, also in high resolution
        Some(limit) => {
            let length = limit.to_px(style.resolution.along);
            max_len::fit_to(&label, length, Align::Left)
        }
        None => label,
    };
    Ok(Rendered::new(bitmap, size))
}

/// `-a` along the label: `left` is the start of the text.
fn along(align: Align) -> VAlign {
    match align {
        Align::Left => VAlign::Top,
        Align::Center => VAlign::Center,
        Align::Right => VAlign::Bottom,
    }
}

/// The upright block at its font size, not wider than the tape and not longer than the length.
fn render_block(
    context: &mut Context<'_>,
    block: &Block<'_>,
    lines: &[Line],
    style: &LabelStyle,
) -> Result<Rendered, RenderError> {
    let extra = style.measure_extra.as_str();
    let fonts = block.fonts();
    let automatic = line::is_automatic(&fonts);
    let min = block.settings.min_size();
    let mut size = line::largest(&fonts, FontSize::AUTOMATIC);
    if automatic {
        let smallest = block.layout(context, min, extra);
        if smallest.width > block.space {
            return Err(TextError::FontSizeNotFound.into());
        }
        // text without ink would fit at every size (Q-251)
        let found = if smallest.has_ink() {
            block.search(context, extra)
        } else {
            None
        };
        size = found.unwrap_or(min);
    }
    let mut layout = block.layout(context, size, extra);
    // `--vbox cap` and `--tight-lines`: smaller until no dot is shared (Q-139, Q-143)
    let mut drawn = block.draw(context, &layout, size, &mut Problems::strict());
    while let (Err(error), true) = (&drawn, automatic && block.settings.shrinks()) {
        if !block.settings.shrinkable(error) {
            break;
        }
        match smaller(size, min) {
            Some(next) => size = next,
            // `-f`: at the smallest size with warnings (FR-CLI-14)
            None if style.force => break,
            None => return Err(TextError::FontSizeNotFound.into()),
        }
        layout = block.layout(context, size, extra);
        drawn = block.draw(context, &layout, size, &mut Problems::strict());
    }
    context.events.extend(line::size_events(&fonts, size));
    let mut problems = Problems::new(style.force);
    if layout.width > block.space {
        problems.report(TextError::TooLarge {
            size: line::largest(&fonts, size),
            lines: lines.len().max(1),
        })?;
    }
    let mut bitmap = block.draw(context, &layout, size, &mut problems)?;
    if let Some(limit) = block.limit.filter(|_| !block.fits_along(&layout)) {
        let dpi = block.resolution.along;
        problems.report(limit.too_long(lines, bitmap.height(), dpi))?;
        bitmap = fit_rows(&bitmap, limit.to_px(dpi), along(style.align()));
    }
    context.events.extend(problems.into_warnings());
    Ok(Rendered::new(bitmap, automatic.then_some(size)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedded::{RobotoStyle, roboto_face};

    #[test]
    fn fr_lay_09_letters() {
        let split = |text: &str| letters(text).join("|");
        assert_eq!(split("fi 1"), "f|i| |1");
        // combining diaeresis, emoji with skin tone and joiner, two flags, Hangul jamo
        assert_eq!(split("A\u{308}b"), "A\u{308}|b");
        assert_eq!(
            split("\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}x"),
            "\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}|x"
        );
        assert_eq!(
            split("\u{1f1e8}\u{1f1ed}\u{1f1e9}\u{1f1ea}"),
            "\u{1f1e8}\u{1f1ed}|\u{1f1e9}\u{1f1ea}"
        );
        assert_eq!(
            split("\u{1112}\u{1161}\u{11ab}a"),
            "\u{1112}\u{1161}\u{11ab}|a"
        );
        assert_eq!(split(""), "");
    }

    #[test]
    fn fr_lay_09_columns_by_align() {
        // Q-155 (5): exactly centered, also half a row off
        let block = ["ab", "abcde"].map(str::to_owned);
        let lines = line::lines_of(
            &block.into_iter().collect(),
            &LabelStyle::default_for_tests(),
        );
        let fonts = || {
            lines.iter().map(|line| LineFont {
                settings: Rc::clone(&line.font),
                face: roboto_face(RobotoStyle::new(400.0, false)).unwrap().clone(),
            })
        };
        let starts = |align| {
            let (columns, rows) = columns(lines.iter().zip(fonts()), align);
            assert_eq!(rows, 5);
            columns.iter().map(|c| c.start).collect::<Vec<_>>()
        };
        assert_eq!(starts(Align::Left), [0, 0]);
        assert_eq!(starts(Align::Center), [3, 0]);
        assert_eq!(starts(Align::Right), [6, 0]);
        assert_eq!(at(&[10, 20, 30], 3), 25);
        assert_eq!(at(&[10, 20, 30], 4), 30);
    }
}
