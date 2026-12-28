// SPDX-License-Identifier: GPL-3.0-only
//! The image of the preview (FR-PRV-01, M13.4, Q-192, Q-193): the piece of tape from cut to cut in
//! a box, with its margins, blank tape and scales in cm.
//!
//! Layout and colors are those of the examples the owner approved (Q-193).

mod canvas;

use canvas::{Anchor, Canvas, Color, Fonts, Type, round};

use crate::bitmap::{Bitmap, PngError};
use crate::compose::Margins;
use crate::resolution::Resolution;

const GROUND: Color = [0xf3, 0xf5, 0xf7];
const TAPE: Color = [0xff, 0xff, 0xff];
const INK: Color = [0, 0, 0];
/// Margins before and after the label.
const MARGIN: Color = [0xe3, 0xee, 0xfb];
/// The strip at the edge of the tape that is not printed.
const STRIP: Color = [0xf6, 0xe3, 0xd3];
/// The rest of `--vmargin`.
const VMARGIN: Color = [0xe4, 0xf3, 0xe6];
const BLANK: Color = [0xee, 0xf1, 0xf4];
const HATCH: Color = [0xa9, 0xb4, 0xbf];
const BOX: Color = [0x5b, 0x70, 0x83];
const RULER: Color = [0x4f, 0x6f, 0x8f];
const TEXT: Color = [0x44, 0x60, 0x7c];
const MEASURE: Color = [0xb0, 0x71, 0x3c];

const TITLE: Type = Type {
    size: 28.0,
    bold: true,
};
const TOTAL: Type = Type {
    size: 24.0,
    bold: true,
};
const NUMBER: Type = Type {
    size: 24.0,
    bold: false,
};
const SMALL: Type = Type {
    size: 20.0,
    bold: false,
};

/// Space around the box: left, right, top, bottom.
const LEFT: i32 = 190;
const RIGHT: i32 = 110;
const TOP: i32 = 215;
const BOTTOM: i32 = 130;

/// Magnification without a limit by the length, and its largest value.
const MIN_SCALE: u32 = 4;
const MAX_SCALE: u32 = 8;
/// Length in px up to which a piece is magnified by more than [`MIN_SCALE`].
const COMFORTABLE: u32 = 2400;
/// Length in px of the image that a smaller magnification keeps (Q-193 (2)).
const MAX_LENGTH: u32 = 16_000;

const MM_PER_INCH: f64 = 25.4;

/// A label on its piece of tape; lengths in dots along the tape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The label in the print width, without overlap.
    pub label: Bitmap,
    /// `--vmargin` along the label.
    pub vmargins: Vec<Margins>,
    /// Blank tape at the start that belongs to the piece.
    pub blank_before: u32,
    /// Margin before the label.
    pub before: u32,
    /// Margin after the label.
    pub after: u32,
    /// Blank tape at the end up to the minimum length.
    pub blank_after: u32,
}

impl Piece {
    fn length(&self) -> u32 {
        self.blank_before + self.before + self.label.width() + self.after + self.blank_after
    }
}

/// What the preview shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapePreview {
    /// First line of the header.
    pub title: String,
    /// Second line of the header.
    pub details: String,
    /// Resolution of the labels.
    pub resolution: Resolution,
    /// The strip at each edge of the tape outside the print width; 0 if not known.
    pub edge: u32,
    /// The labels, with a cut between two of them.
    pub pieces: Vec<Piece>,
    /// No cut after the last label (`--chain`).
    pub open_end: bool,
}

impl TapePreview {
    /// The image as an RGB PNG.
    ///
    /// # Errors
    /// [`PngError`] if encoding fails.
    pub fn encode_png(&self) -> Result<Vec<u8>, PngError> {
        Drawing::new(self).draw().encode_png()
    }

    /// Rows of the tape in dots.
    fn height(&self) -> u32 {
        let label = self.pieces.first().map_or(0, |piece| piece.label.height());
        label + 2 * self.edge
    }

    fn length(&self) -> u32 {
        self.pieces.iter().map(Piece::length).sum()
    }

    /// Pixels of the image per dot across the tape: a whole factor (Q-193 (2)).
    fn scale(&self) -> u32 {
        let length = (self.length() / self.resolution.stretch()).max(1);
        let comfortable = (COMFORTABLE / length).clamp(MIN_SCALE, MAX_SCALE);
        let limit = MAX_LENGTH.saturating_sub(LEFT.unsigned_abs() + RIGHT.unsigned_abs());
        comfortable.min(limit / length).max(1)
    }
}

/// `dots` in mm at `dpi` with one decimal, without `.0`.
fn mm(dots: u32, dpi: u32) -> String {
    let text = format!(
        "{:.1}",
        f64::from(dots) * MM_PER_INCH / f64::from(dpi.max(1))
    );
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

/// Length of the tick at `mm`.
fn tick(mm: i32) -> i32 {
    match mm {
        _ if mm % 10 == 0 => 26,
        _ if mm % 5 == 0 => 18,
        _ => 10,
    }
}

struct Drawing<'a> {
    preview: &'a TapePreview,
    canvas: Canvas,
    fonts: Fonts,
    /// Pixels per dot across the tape.
    scale: u32,
    /// First and last row of the tape.
    rows: (i32, i32),
    /// First column and the one after the last of all pieces.
    columns: (i32, i32),
}

/// A side of the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl<'a> Drawing<'a> {
    fn new(preview: &'a TapePreview) -> Self {
        let scale = preview.scale();
        let fonts = Fonts::new();
        let across = |dots: u32| i32::try_from(dots * scale).unwrap_or(i32::MAX / 4);
        let length = u64::from(preview.length()) * u64::from(scale);
        let length = length / u64::from(preview.resolution.stretch());
        let length = i32::try_from(length).unwrap_or(i32::MAX / 4);
        let bottom = TOP + across(preview.height());
        let header = fonts
            .width(&preview.title, TITLE)
            .max(fonts.width(&preview.details, SMALL));
        let width = (LEFT + length + RIGHT).max(round(f64::from(header)) + 48);
        Self {
            preview,
            canvas: Canvas::new(width, bottom + BOTTOM, GROUND),
            fonts,
            scale,
            rows: (TOP, bottom),
            columns: (LEFT, LEFT + length),
        }
    }

    /// Column of the dot `dots` after the start of the first piece.
    fn column(&self, dots: u32) -> i32 {
        let stretch = u64::from(self.preview.resolution.stretch());
        let offset = u64::from(dots) * u64::from(self.scale) / stretch;
        LEFT + i32::try_from(offset).unwrap_or(i32::MAX / 4)
    }

    /// Row of the dot `dots` below the upper edge of the tape.
    fn row(&self, dots: u32) -> i32 {
        TOP + i32::try_from(dots * self.scale).unwrap_or(i32::MAX / 4)
    }

    /// Pixels per millimetre.
    fn per_mm(&self) -> f64 {
        f64::from(self.preview.resolution.across) / MM_PER_INCH * f64::from(self.scale)
    }

    fn text(&mut self, text: &str, at: (i32, i32), anchor: Anchor, style: Type, color: Color) {
        self.canvas
            .text(&self.fonts, text, at, anchor, style, color);
    }

    /// A text on its own ground, so that lines below it do not disturb it.
    fn boxed_text(&mut self, text: &str, at: (i32, i32), style: Type, ground: Color) {
        let half = round(f64::from(self.fonts.width(text, style)) / 2.0) + 4;
        self.canvas
            .fill((at.0 - half, at.0 + half), (at.1 - 14, at.1 + 14), ground);
        self.text(text, at, Anchor::Middle, style, TEXT);
    }

    fn draw(mut self) -> Canvas {
        let preview = self.preview;
        self.text(&preview.title, (24, 32), Anchor::Left, TITLE, TEXT);
        self.text(&preview.details, (24, 66), Anchor::Left, SMALL, TEXT);
        let mut start = 0;
        for piece in &preview.pieces {
            self.piece(piece, start);
            start += piece.length();
        }
        let mut start = 0;
        for (index, piece) in preview.pieces.iter().enumerate() {
            self.measures(piece, start, index);
            start += piece.length();
        }
        self.outline();
        // the scale of a single label starts at its image, that of several at each cut (Q-193)
        if let [piece] = preview.pieces.as_slice() {
            let first = piece.blank_before + piece.before;
            self.ruler_along(first, piece.label.width(), Side::Top);
        } else {
            let mut start = 0;
            for piece in &preview.pieces {
                self.ruler_along(start, piece.length(), Side::Top);
                start += piece.length();
            }
        }
        self.ruler_along(0, preview.length(), Side::Bottom);
        self.ruler_across(Side::Left);
        self.ruler_across(Side::Right);
        let total = mm(preview.length(), preview.resolution.along);
        let at = (self.columns.1, self.rows.1 + 88);
        self.text(&format!("total {total} mm"), at, Anchor::Right, TOTAL, TEXT);
        self.canvas
    }

    /// The tape of a piece with its label, from the dot `start`.
    fn piece(&mut self, piece: &Piece, start: u32) {
        let edge = self.preview.edge;
        let height = self.preview.height();
        let rows = self.rows;
        let margin = start + piece.blank_before;
        let label = margin + piece.before;
        let label_end = label + piece.label.width();
        let margin_end = label_end + piece.after;
        let end = start + piece.length();
        let columns = |drawing: &Self, from, to| (drawing.column(from), drawing.column(to));

        let all = columns(self, margin, margin_end);
        self.canvas.fill(all, rows, MARGIN);
        let own = columns(self, label, label_end);
        self.canvas.fill(own, rows, TAPE);
        let mut column = label;
        for margins in &piece.vmargins {
            let own = columns(self, column, (column + margins.width).min(label_end));
            let top = (self.row(edge), self.row(edge + margins.top));
            let bottom = (
                self.row(height - edge - margins.bottom),
                self.row(height - edge),
            );
            self.canvas.fill(own, top, VMARGIN);
            self.canvas.fill(own, bottom, VMARGIN);
            column += margins.width;
        }
        self.canvas.fill(all, (rows.0, self.row(edge)), STRIP);
        self.canvas
            .fill(all, (self.row(height - edge), rows.1), STRIP);
        for y in 0..piece.label.height() {
            let row = (self.row(edge + y), self.row(edge + y + 1));
            for x in (0..piece.label.width()).filter(|&x| piece.label.get(x, y)) {
                let first = self.column(label + x);
                // at least one pixel, also where a pixel holds two dots
                let last = self.column(label + x + 1).max(first + 1);
                self.canvas.fill((first, last), row, INK);
            }
        }
        self.blank(start, margin);
        self.blank(margin_end, end);
    }

    /// Hatched blank tape with its length, if there is space for it.
    fn blank(&mut self, from: u32, to: u32) {
        if from == to {
            return;
        }
        let columns = (self.column(from), self.column(to));
        self.canvas.hatch(columns, self.rows, BLANK, HATCH);
        let length = mm(to - from, self.preview.resolution.along);
        let text = format!("blank {length} mm");
        if self.fonts.width(&text, SMALL) + 24.0 < canvas_width(columns) {
            let middle = (
                i32::midpoint(columns.0, columns.1),
                i32::midpoint(self.rows.0, self.rows.1),
            );
            self.boxed_text(&text, middle, SMALL, BLANK);
        }
    }

    /// The box from cut to cut, with a line at every cut; dashed where it stays open.
    fn outline(&mut self) {
        let (top, bottom) = self.rows;
        let (left, right) = self.columns;
        self.canvas
            .fill((left - 1, right + 2), (top - 1, top + 2), BOX);
        self.canvas
            .fill((left - 1, right + 2), (bottom - 1, bottom + 2), BOX);
        self.canvas.fill((left - 1, left + 2), (top, bottom), BOX);
        let mut end = 0;
        for (index, piece) in self.preview.pieces.iter().enumerate() {
            end += piece.length();
            let column = self.column(end);
            if self.preview.open_end && index + 1 == self.preview.pieces.len() {
                let mut row = top;
                while row < bottom {
                    let dash = (row, (row + 10).min(bottom));
                    self.canvas.fill((column - 1, column + 2), dash, BOX);
                    row += 24;
                }
            } else {
                self.canvas
                    .fill((column - 2, column + 2), (top - 8, bottom + 8), BOX);
            }
        }
    }

    /// The measures of the margins: along the tape above every label, across it at the left.
    fn measures(&mut self, piece: &Piece, start: u32, index: usize) {
        let first = index == 0;
        let last = index + 1 == self.preview.pieces.len();
        let margin = start + piece.blank_before;
        let label_end = margin + piece.before + piece.label.width();
        // next to a cut away from it, so that the measures of two labels do not collide
        let before = if first { Anchor::Middle } else { Anchor::Left };
        self.measure_along(margin, piece.before, before);
        let after = if last { Anchor::Middle } else { Anchor::Right };
        self.measure_along(label_end, piece.after, after);
        if first {
            let edge = self.preview.edge;
            let (top, bottom) = piece
                .vmargins
                .first()
                .map_or((0, 0), |margins| (margins.top, margins.bottom));
            let height = self.preview.height();
            self.measure_across(0, edge + top);
            self.measure_across(height - edge - bottom, edge + bottom);
        }
    }

    fn measure_along(&mut self, from: u32, dots: u32, anchor: Anchor) {
        if dots == 0 {
            return;
        }
        let row = TOP - 74;
        let (a, b) = (self.column(from), self.column(from + dots));
        for x in [a, b] {
            self.canvas.fill((x, x + 1), (row, TOP), MEASURE);
            self.canvas
                .fill((x - 1, x + 2), (row - 9, row + 10), MEASURE);
        }
        self.canvas.fill((a, b), (row - 1, row + 2), MEASURE);
        let x = match anchor {
            Anchor::Left => a + 8,
            Anchor::Middle => i32::midpoint(a, b),
            Anchor::Right => b - 8,
        };
        let text = format!("{} mm", mm(dots, self.preview.resolution.along));
        self.text(&text, (x, row - 22), anchor, SMALL, MEASURE);
    }

    fn measure_across(&mut self, from: u32, dots: u32) {
        if dots == 0 {
            return;
        }
        let column = LEFT - 74;
        let (a, b) = (self.row(from), self.row(from + dots));
        for y in [a, b] {
            self.canvas.fill((column, LEFT), (y, y + 1), MEASURE);
            self.canvas
                .fill((column - 9, column + 10), (y - 1, y + 2), MEASURE);
        }
        self.canvas.fill((column - 1, column + 2), (a, b), MEASURE);
        let text = format!("{} mm", mm(dots, self.preview.resolution.across));
        let at = (column - 14, i32::midpoint(a, b));
        self.text(&text, at, Anchor::Right, SMALL, MEASURE);
    }

    /// A scale in cm with ticks for mm along the tape, from the dot `from` on.
    fn ruler_along(&mut self, from: u32, dots: u32, side: Side) {
        let (start, end) = (self.column(from), self.column(from + dots));
        let (row, sign) = if side == Side::Top {
            (self.rows.0 - 3, -1)
        } else {
            (self.rows.1 + 3, 1)
        };
        self.canvas.fill((start, end), (row - 1, row + 1), RULER);
        for (mm, offset) in self.ticks(end - start) {
            let x = start + offset;
            let half = i32::from(mm % 10 == 0);
            let other = row + sign * tick(mm);
            let rows = (row.min(other), row.max(other));
            self.canvas.fill((x - 1, x + 1 + half), rows, RULER);
        }
        for (mm, offset) in self.ticks(end - start).filter(|(mm, _)| mm % 10 == 0) {
            let text = if mm == 0 {
                "0 cm".to_owned()
            } else {
                (mm / 10).to_string()
            };
            let at = (start + offset, row + sign * 42);
            self.boxed_text(&text, at, NUMBER, GROUND);
        }
    }

    /// The scale of the height of the tape.
    fn ruler_across(&mut self, side: Side) {
        let (top, bottom) = self.rows;
        let (column, sign) = if side == Side::Left {
            (self.columns.0 - 3, -1)
        } else {
            // beside the dashes of an open end
            let gap = if self.preview.open_end { 20 } else { 3 };
            (self.columns.1 + gap, 1)
        };
        self.canvas
            .fill((column - 1, column + 1), (top, bottom), RULER);
        for (mm, offset) in self.ticks(bottom - top) {
            let y = top + offset;
            let half = i32::from(mm % 10 == 0);
            let other = column + sign * tick(mm);
            let columns = (column.min(other), column.max(other));
            self.canvas.fill(columns, (y - 1, y + 1 + half), RULER);
        }
        for (mm, offset) in self.ticks(bottom - top).filter(|(mm, _)| mm % 10 == 0) {
            let at = (column + sign * 42, top + offset);
            self.boxed_text(&(mm / 10).to_string(), at, NUMBER, GROUND);
        }
    }

    /// Every whole mm up to `length` px with its place.
    fn ticks(&self, length: i32) -> impl Iterator<Item = (i32, i32)> + use<> {
        let per_mm = self.per_mm();
        // a scale that ends within a dot of a mm still shows it
        let tolerance = i32::try_from(self.scale).unwrap_or(1);
        (0..)
            .map(move |mm| (mm, round(f64::from(mm) * per_mm)))
            .take_while(move |(_, offset)| *offset <= length + tolerance)
    }
}

/// Number of columns as a text width.
#[allow(clippy::cast_precision_loss)] // compared with the width of a text
fn canvas_width((from, to): (i32, i32)) -> f32 {
    (to - from) as f32
}
