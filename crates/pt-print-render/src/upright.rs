// SPDX-License-Identifier: GPL-3.0-only
//! `--vertical` (FR-LAY-09, M12.4, Q-155): upright letters one below the other along the tape,
//! every line of the block a column. The rows of letters are placed along the label as
//! FR-TXT-07 places lines across the tape; the upright block is then turned by `--angle`.

use std::rc::Rc;

use swash::text::{ClusterBreak, Codepoint};

use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::length::Length;
use crate::line::{self, Line, LineFont, first_text};
use crate::max_len;
use crate::resolution::Resolution;
use crate::rotate::fit_rows;
use crate::text::{Align, Face, Ligatures, MEASURE_SUFFIX, TextBox, TextError, TextEvent, smaller};
use crate::vertical::{
    self, Angle, Frame, LineBox, LineDistribution, LineInk, Measures, Problems, VAlign, Vertical,
};

/// One point in hundredths.
const POINT: u32 = 100;

/// One step of the second stage of the search: 0.1 pt (FR-TXT-04).
const TENTH: u32 = 10;

/// A column: the letters of one line of the block.
struct Column {
    letters: Vec<String>,
    /// Twice the row of its first letter; odd with `-a center` and an odd difference to the
    /// longest column, which then stands half a row off the others.
    start: usize,
}

/// A letter in the upright block: its ink relative to the origin (`x`, `baseline`).
struct Letter {
    column: usize,
    index: usize,
    ink: TextBox,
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
}

/// What stays the same at every font size.
struct Block<'a> {
    /// The font and the face of every column.
    fonts: Vec<Rc<LineFont>>,
    faces: Vec<Face>,
    lines: &'a [Line],
    columns: Vec<Column>,
    /// Number of rows: the letters of the longest column.
    rows: usize,
    /// `--vmargin` excluded: the space across the tape in px.
    space: i64,
    /// `--max-length` or `--fixed-length`: the option, its value and px at the dpi across the tape.
    limit: Option<(&'static str, Length, i64)>,
    /// `evenly` and `between` spread the rows over `--fixed-length` (Q-155).
    spread: bool,
    /// The options that place the rows; `--valign` acts across the tape instead.
    vertical: Vertical,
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

/// The columns of `lines`, the shorter ones placed along the longest one by `align`, and the
/// number of rows.
fn columns(lines: &[Line], align: Align) -> (Vec<Column>, usize) {
    let split: Vec<Vec<String>> = lines.iter().map(|line| letters(&line.text)).collect();
    let rows = split.iter().map(Vec::len).max().unwrap_or(0);
    let columns = split
        .into_iter()
        .map(|letters| {
            let missing = rows - letters.len();
            let start = match align {
                Align::Left => 0,
                Align::Center => missing,
                Align::Right => 2 * missing,
            };
            Column { letters, start }
        })
        .collect();
    (columns, rows)
}

impl Block<'_> {
    /// Lays the block out at `size`, the rows spread over the length if [`spread`](Self::spread).
    fn layout(&self, context: &mut Context<'_>, size: FontSize, extra: &str) -> Layout {
        let length = self.limit.filter(|_| self.spread).map(|limit| limit.2);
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
        let inks: Vec<Vec<TextBox>> = self
            .columns
            .iter()
            .zip(self.faces.iter().zip(&self.fonts))
            .map(|(column, (face, font))| {
                let size = font.size_at(size);
                let measure =
                    |letter: &String| context.engine.measure(face, letter, size, self.resolution);
                column.letters.iter().map(measure).collect()
            })
            .collect();
        let baselines = self.baselines(context, size, extra, &inks, spread);
        let gap = match self.vertical.column_gap {
            Some(gap) => i64::from(gap.to_px(across)),
            None => half(line::largest(&self.fonts, size), across),
        };
        let mut placed = Vec::new();
        let mut x = 0;
        for (number, (column, inks)) in self.columns.iter().zip(&inks).enumerate() {
            if number > 0 {
                x += gap;
            }
            let width = inks.iter().map(TextBox::width).max().unwrap_or(0);
            for (index, ink) in inks.iter().enumerate() {
                placed.push(Letter {
                    column: number,
                    index,
                    ink: *ink,
                    x: x + i64::from((width - ink.width()) / 2 - ink.left),
                    baseline: at(&baselines, column.start + 2 * index),
                });
            }
            x += i64::from(width);
        }
        let inked = || placed.iter().filter(|letter| letter.ink.height() > 0);
        let top = inked().map(|l| l.baseline + i64::from(l.ink.top)).min();
        let bottom = inked().map(|l| l.baseline + i64::from(l.ink.bottom)).max();
        Layout {
            letters: placed,
            width: x,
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
        inks: &[Vec<TextBox>],
        spread: Option<i64>,
    ) -> Vec<i64> {
        let suffix = format!("{MEASURE_SUFFIX}{}", self.vertical.measuring_extra(extra));
        // columns in different fonts or sizes share the rows (Q-214)
        let mut font_measures: Option<Measures> = None;
        let mut suffix_ink = TextBox::default();
        line::by_font(&self.fonts, |same| {
            let (face, size) = (&self.faces[same[0]], self.fonts[same[0]].size_at(size));
            let ink = context.engine.measure(face, &suffix, size, self.resolution);
            suffix_ink = suffix_ink.union(ink);
            let next = context.engine.font_measures(face, size, self.resolution);
            font_measures = Some(font_measures.map_or(next, |others| others.beside(next)));
        });
        // the ink of the letters on each row, those between two rows apart
        let mut on_row: Vec<Vec<TextBox>> = vec![Vec::new(); self.rows];
        let mut texts: Vec<(i64, i64)> = Vec::new();
        let edges = |ink: &TextBox| (i64::from(ink.top), i64::from(ink.bottom));
        let (suffix_top, suffix_bottom) = edges(&suffix_ink);
        for (column, inks) in self.columns.iter().zip(inks) {
            for (index, ink) in inks.iter().enumerate().filter(|(_, ink)| ink.height() > 0) {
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
        let vertical = &self.vertical;
        let highest = rows.iter().map(|row| row.1 - row.0).max().unwrap_or(0);
        let edges = vertical.box_edges(measures);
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
        let pitch = vertical.minimum(measures, measures, self.resolution.across);
        let gaps = i64::try_from(rows.len().saturating_sub(1)).unwrap_or(0);
        let block = gaps * pitch + line_box.height;
        let frame = Frame {
            print_width: block.max(spread.unwrap_or(0)),
            boxes: vec![line_box; rows.len()],
            explicit: Some(vec![pitch; rows.len()]),
            stack: vec![pitch; rows.len()],
        };
        // The limits along the label are checked with the ink; a frame that is too small only
        // moves the whole block.
        let unused = TextError::FontSizeNotFound;
        vertical::place_with(vertical, &inks, &frame, unused, &mut Problems::new(true))
            .map_or_else(|_| Vec::new(), |placement| placement.baselines)
    }

    fn fits(&self, layout: &Layout) -> bool {
        layout.width <= self.space
            && self
                .limit
                .is_none_or(|(_, _, length)| layout.length() <= length)
    }

    /// The largest size of the search grid (FR-TXT-04, FR-LAY-03) at which the block fits, found
    /// by bisection, as large sizes are slow to measure; `None` if the smallest one does not fit.
    fn search(&self, context: &mut Context<'_>, extra: &str) -> Option<FontSize> {
        let mut fits = |size: u32| {
            let layout = self.layout(context, FontSize::centi_points(size), extra);
            self.fits(&layout)
        };
        let min = self.vertical.min_size().as_centi_points();
        let max = self
            .vertical
            .max_font_size
            .map_or(u32::MAX / 2, FontSize::as_centi_points);
        if min > max || !fits(min) {
            return None;
        }
        // whole points above the minimum: `low` fits, `high` does not
        let size = |points: u32| min.saturating_add(points.saturating_mul(POINT));
        let (mut low, mut high) = (0, 8);
        while size(high) <= max && fits(size(high)) {
            (low, high) = (high, high * 2);
        }
        while high - low > 1 {
            let middle = low.midpoint(high);
            if size(middle) <= max && fits(size(middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        let mut found = size(low);
        for _ in 1..POINT / TENTH {
            if found + TENTH > max || !fits(found + TENTH) {
                break;
            }
            found += TENTH;
        }
        Some(FontSize::centi_points(found))
    }

    /// Draws the letters into an image of the whole block; letters of a column with a common dot
    /// are reported to `problems`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn draw(
        &self,
        context: &mut Context<'_>,
        layout: &Layout,
        size: FontSize,
        problems: &mut Problems,
    ) -> Result<Bitmap, TextError> {
        let width = layout.width.max(0) as u32;
        let mut bitmap = Bitmap::new(width, layout.length().max(0) as u32);
        // the letters below a letter that may reach up to it: all later ones of its column
        let mut drawn: Vec<(usize, usize, i64, i64, Bitmap)> = Vec::new();
        for letter in &layout.letters {
            let text = self
                .columns
                .get(letter.column)
                .and_then(|column| column.letters.get(letter.index));
            let Some(text) = text.filter(|_| letter.ink.height() > 0) else {
                continue;
            };
            let ink = letter.ink;
            let mut dots = Bitmap::new(ink.width() as u32, ink.height() as u32);
            context.engine.draw(
                &self.faces[letter.column],
                &mut dots,
                -ink.left,
                -ink.top,
                text,
                self.fonts[letter.column].size_at(size),
                self.resolution,
            );
            let left = letter.x + i64::from(ink.left);
            let top = letter.baseline + i64::from(ink.top) - layout.top;
            for (column, index, other_left, other_top, other) in &drawn {
                if *column == letter.column
                    && common_dot(&dots, left, top, other, *other_left, *other_top)
                {
                    problems.report(TextError::LettersOverlap {
                        line: self
                            .lines
                            .get(letter.column)
                            .map_or_else(String::new, |line| line.text.clone()),
                        first: index + 1,
                        second: letter.index + 1,
                    })?;
                }
            }
            for y in 0..dots.height() {
                for x in (0..dots.width()).filter(|&x| dots.get(x, y)) {
                    let (x, y) = (left + i64::from(x), top + i64::from(y));
                    if x >= 0 && y >= 0 {
                        bitmap.set(x as u32, y as u32, true);
                    }
                }
            }
            drawn.push((letter.column, letter.index, left, top, dots));
        }
        Ok(bitmap)
    }
}

/// Half of `size` in px, rounded: the default of `--column-gap` (Q-155).
#[allow(clippy::cast_possible_truncation)]
fn half(size: FontSize, dpi: u32) -> i64 {
    (size.to_px(dpi) / 2.0).round() as i64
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

/// Whether a dot is black in both `a` at (`ax`, `ay`) and `b` at (`bx`, `by`).
fn common_dot(a: &Bitmap, ax: i64, ay: i64, b: &Bitmap, bx: i64, by: i64) -> bool {
    let black = |x: i64, y: i64| match (u32::try_from(x), u32::try_from(y)) {
        (Ok(x), Ok(y)) => b.get(x, y),
        _ => false,
    };
    if ay >= by + i64::from(b.height()) || by >= ay + i64::from(a.height()) {
        return false;
    }
    (0..a.height()).any(|y| {
        (0..a.width()).any(|x| a.get(x, y) && black(i64::from(x) + ax - bx, i64::from(y) + ay - by))
    })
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
) -> Result<Bitmap, RenderError> {
    let mut faces = Vec::with_capacity(lines.len());
    for line in lines {
        faces.push(context.face(
            &line.font.font,
            &line.font.symbol_fonts,
            Ligatures::Standard,
        )?);
    }
    // rendered at the dpi across the tape and stretched after turning, like images (FR-PRN-07)
    let resolution = Resolution::square(style.resolution.across);
    let limit = match (style.vertical.max_len, style.vertical.fixed_len) {
        (Some(length), _) => Some(("max-length", length)),
        (None, Some(length)) => Some(("fixed-length", length)),
        (None, None) => None,
    }
    .map(|(option, length)| (option, length, i64::from(length.to_px(resolution.along))));
    let fixed = style.vertical.max_len.is_none() && style.vertical.fixed_len.is_some();
    let (columns, rows) = columns(lines, style.align());
    let block = Block {
        fonts: line::fonts(lines),
        faces,
        lines,
        columns,
        rows,
        space: i64::from(style.print_width),
        limit,
        spread: fixed
            && matches!(
                style.vertical.distribution,
                LineDistribution::Evenly | LineDistribution::Between
            ),
        vertical: Vertical {
            valign: VAlign::Center,
            ..style.vertical
        },
        resolution,
    };
    let bitmap = render_block(context, &block, style)?;
    let bitmap = match limit {
        Some((_, length, _)) if fixed => fit_rows(
            &bitmap,
            length.to_px(resolution.along),
            along(style.align()),
        ),
        _ => bitmap,
    };
    let turned = if style.vertical.angle == Angle::ThreeQuarters {
        bitmap.rotate_clockwise()
    } else {
        bitmap.rotate_counterclockwise()
    };
    let label = fit_rows(&turned, style.print_width, style.vertical.valign)
        .stretch_along(style.resolution.stretch());
    Ok(match limit {
        // exactly the length along the tape, also in high resolution
        Some((_, length, _)) if fixed => {
            max_len::fit_to(&label, length.to_px(style.resolution.along), Align::Left)
        }
        _ => label,
    })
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
    style: &LabelStyle,
) -> Result<Bitmap, RenderError> {
    let extra = style.measure_extra.as_str();
    let automatic = line::is_automatic(&block.fonts);
    let min = block.vertical.min_size();
    let mut size = line::largest(&block.fonts, FontSize::AUTOMATIC);
    if automatic {
        let smallest = block.layout(context, min, extra);
        if smallest.width > block.space {
            return Err(TextError::FontSizeNotFound.into());
        }
        size = if smallest.width == 0 {
            min // nothing to see
        } else {
            block.search(context, extra).unwrap_or(min)
        };
    }
    let mut layout = block.layout(context, size, extra);
    // `--vbox cap` and `--tight-lines`: smaller until no dot is shared (Q-139, Q-143)
    let mut drawn = block.draw(context, &layout, size, &mut Problems::strict());
    while let (Err(error), true) = (&drawn, automatic && block.vertical.shrinks()) {
        if !block.vertical.shrinkable(error) {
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
    let events = line::size_events(&block.fonts, size);
    context
        .events
        .extend(events.into_iter().map(RenderEvent::Text));
    let mut problems = Problems::new(style.force);
    if layout.width > block.space {
        problems.report(TextError::TooLarge {
            size: line::largest(&block.fonts, size),
            lines: block.lines.len().max(1),
        })?;
    }
    let mut bitmap = block.draw(context, &layout, size, &mut problems)?;
    if let Some((option, max_len, length)) = block.limit
        && layout.length() > length
    {
        let px = max_len.to_px(block.resolution.along);
        problems.report(TextError::TooLong {
            line: first_text(block.lines),
            option,
            length: bitmap.height(),
            max_len,
            max_px: px,
            dpi: block.resolution.along,
        })?;
        bitmap = fit_rows(&bitmap, px, along(style.align()));
    }
    let found = problems.into_found().into_iter();
    context
        .events
        .extend(found.map(|error| RenderEvent::Text(TextEvent::Forced(error))));
    Ok(bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let starts = |align| {
            let (columns, rows) = columns(&lines, align);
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
