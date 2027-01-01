// SPDX-License-Identifier: GPL-3.0-only
//! The image of the preview (FR-PRV-01, M13.4, Q-192, Q-193): the piece of tape from cut to cut in
//! a box, with its margins, blank tape and scales in cm; in original size and below it magnified.
//!
//! Layout and colors are those of the examples the owner approved (Q-193).

mod canvas;
mod captions;

use canvas::{Anchor, Canvas, Color, Fonts, Type, round};
use captions::Captions;

use crate::bitmap::{Bitmap, PngError};
use crate::compose::Margins;
use crate::contents::{Cut, Side as Edge};
use crate::length::{px_per_mm, short_mm};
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
/// Where `-f` cut something off.
const CLIPPED: Color = [0xc6, 0x28, 0x28];
/// The raster line lost at the cut.
const LOST: Color = [0x7b, 0x3f, 0x9e];

const TITLE: Type = Type {
    size: 28.0,
    bold: true,
};
const TOTAL: Type = Type {
    size: 24.0,
    bold: true,
};
const WARNING: Type = Type {
    size: 20.0,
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
const TOP: i32 = 245;
const BOTTOM: i32 = 130;
/// Space above the box in original size, which has no measures: the header and a scale.
const ORIGINAL_TOP: i32 = 190;
/// Space for the scale and the measures above the magnified box below it.
const MAGNIFIED_TOP: i32 = 125;

/// Magnification without a limit by the length, and its largest value.
const MIN_SCALE: u32 = 4;
const MAX_SCALE: u32 = 8;
/// Length in px up to which a piece is magnified by more than [`MIN_SCALE`].
const COMFORTABLE: u32 = 2400;
/// Length in px of the image that a smaller magnification keeps (Q-193 (2)).
const MAX_LENGTH: u32 = 16_000;

/// Thickness in px of the marks where something was cut off.
const CLIPPED_MARK: i32 = 10;

/// The start of a scale along the tape.
const ZERO: &str = "0 cm";

/// A label on its piece of tape; lengths in dots along the tape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The label as high as the print width, all pieces the same, without overlap.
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
    /// Where dots of the label were cut off (`-f`).
    pub cuts: Vec<Cut>,
    /// The raster line that the printer loses here (FR-PRN-10).
    pub lost: Option<LostLine>,
    /// Texts above parts of the label, in order and beside each other.
    pub notes: Vec<Note>,
}

/// A text above a part of the label, e.g. its font size (Q-201).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// The first column of the part in the label and the one after its last.
    pub columns: (u32, u32),
    /// The text.
    pub text: String,
}

/// Raster lines that the printer loses when it stops to cut (FR-PRN-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LostLine {
    /// The first one, in dots after the start of the piece.
    pub at: u32,
    /// About how many.
    pub count: u32,
}

impl Piece {
    fn length(&self) -> u32 {
        self.blank_before + self.before + self.label.width() + self.after + self.blank_after
    }
}

/// A piece with its place among the others.
#[derive(Debug, Clone, Copy)]
struct PlacedPiece<'a> {
    piece: &'a Piece,
    /// The dot where it starts, blank tape included.
    start: u32,
    first: bool,
    last: bool,
}

impl PlacedPiece<'_> {
    /// The dot where its label starts.
    fn label(&self) -> u32 {
        self.start + self.piece.blank_before + self.piece.before
    }
}

/// What the preview shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapePreview {
    /// First line of the header.
    pub title: String,
    /// Second line of the header.
    pub details: String,
    /// Third line of the header.
    pub contents: String,
    /// After the third line, in red.
    pub warning: Option<String>,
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

    /// The pieces, one after the other.
    fn placed(&self) -> impl Iterator<Item = PlacedPiece<'_>> {
        let pieces = self.pieces.iter().enumerate();
        pieces.scan(0, |next, (index, piece)| {
            let start = *next;
            *next += piece.length();
            Some(PlacedPiece {
                piece,
                start,
                first: index == 0,
                last: index + 1 == self.pieces.len(),
            })
        })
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

    /// Whether the view in original size, one pixel per dot across the tape, differs from the
    /// magnified one; not if the piece is so long that it is not magnified.
    fn has_original(&self) -> bool {
        self.scale() > 1
    }
}

/// The measure of `dots` along the tape.
fn measure(dots: u32, resolution: Resolution) -> String {
    format!("{} mm", short_mm(dots, resolution.along))
}

/// The margins before and after a label, each with its first dot, its dots and where its measure
/// stands: next to a cut away from it, so that the measures of two labels do not collide.
fn margins(placed: PlacedPiece<'_>) -> [(u32, u32, Anchor); 2] {
    let PlacedPiece {
        piece, first, last, ..
    } = placed;
    let label = placed.label();
    let before = if first { Anchor::Middle } else { Anchor::Left };
    let after = if last { Anchor::Middle } else { Anchor::Right };
    [
        (label - piece.before, piece.before, before),
        (label + piece.label.width(), piece.after, after),
    ]
}

/// The place of the measure between the columns `a` and `b`.
fn anchored((a, b): (i32, i32), anchor: Anchor) -> i32 {
    match anchor {
        Anchor::Left => a + 8,
        Anchor::Middle => i32::midpoint(a, b),
        Anchor::Right => b - 8,
    }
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
    /// The view being drawn.
    view: View,
    /// The texts above the magnified view.
    captions: Captions,
    /// The third line of the header with the notes that have no place above the label.
    contents: String,
    /// The view in original size above the magnified one.
    original: Option<View>,
}

/// Place and size of the tape in the image.
#[derive(Debug, Clone, Copy)]
struct View {
    /// Pixels per dot across the tape.
    scale: u32,
    /// First and last row of the tape.
    rows: (i32, i32),
    /// First column and the one after the last of all pieces.
    columns: (i32, i32),
    /// Dots along the tape per dot across it.
    stretch: u32,
    /// Magnified: with the measures of the margins and thicker lines.
    magnified: bool,
}

impl View {
    fn new(preview: &TapePreview, scale: u32, top: i32, magnified: bool) -> Self {
        let length = u64::from(preview.length()) * u64::from(scale);
        let length = length / u64::from(preview.resolution.stretch());
        let length = i32::try_from(length).unwrap_or(i32::MAX / 4);
        let height = i32::try_from(preview.height() * scale).unwrap_or(i32::MAX / 4);
        Self {
            scale,
            rows: (top, top + height),
            columns: (LEFT, LEFT + length),
            stretch: preview.resolution.stretch(),
            magnified,
        }
    }

    /// Column of the dot `dots` after the start of the first piece.
    fn column(&self, dots: u32) -> i32 {
        let offset = u64::from(dots) * u64::from(self.scale) / u64::from(self.stretch);
        self.columns.0 + i32::try_from(offset).unwrap_or(i32::MAX / 4)
    }

    /// The middle of the dot `at`.
    fn middle(&self, at: u32) -> i32 {
        i32::midpoint(self.column(at), self.column(at + 1))
    }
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
        let fonts = Fonts::new();
        let original = preview
            .has_original()
            .then(|| View::new(preview, 1, ORIGINAL_TOP, false));
        let top = original.map_or(TOP, |view| view.rows.1 + BOTTOM + MAGNIFIED_TOP);
        let view = View::new(preview, preview.scale(), top, true);
        let bottom = view.rows.1;
        let captions = Captions::new(preview, &view, &fonts);
        let contents = captions.header(&preview.contents, &fonts);
        let warning = preview
            .warning
            .as_ref()
            .map_or(0.0, |warning| fonts.width(warning, WARNING) + 24.0);
        let header = fonts
            .width(&preview.title, TITLE)
            .max(fonts.width(&preview.details, SMALL))
            .max(fonts.width(&contents, SMALL) + warning);
        let width = (view.columns.1 + RIGHT).max(round(f64::from(header)) + 48);
        Self {
            preview,
            canvas: Canvas::new(width, bottom + BOTTOM, GROUND),
            fonts,
            view,
            captions,
            contents,
            original,
        }
    }

    fn column(&self, dots: u32) -> i32 {
        self.view.column(dots)
    }

    /// Row of the dot `dots` below the upper edge of the tape.
    fn row(&self, dots: u32) -> i32 {
        self.view.rows.0 + i32::try_from(dots * self.view.scale).unwrap_or(i32::MAX / 4)
    }

    /// Pixels per millimetre.
    fn per_mm(&self) -> f64 {
        px_per_mm(self.preview.resolution.across) * f64::from(self.view.scale)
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
        let contents = std::mem::take(&mut self.contents);
        self.text(&contents, (24, 96), Anchor::Left, SMALL, TEXT);
        if let Some(warning) = &preview.warning {
            let width = f64::from(self.fonts.width(&contents, SMALL));
            let gap = if contents.is_empty() { 0 } else { 14 };
            let at = (24 + round(width) + gap, 96);
            self.text(warning, at, Anchor::Left, WARNING, CLIPPED);
        }
        let magnified = self.view;
        for view in self.original.into_iter().chain([magnified]) {
            self.view = view;
            self.draw_view();
        }
        self.canvas
    }

    /// The tape with its box and scales.
    fn draw_view(&mut self) {
        let preview = self.preview;
        for placed in preview.placed() {
            self.piece(placed);
        }
        if self.view.magnified {
            for placed in preview.placed() {
                self.measures(placed);
            }
            self.captions();
        }
        self.outline();
        // the scale of a single label starts at its image, that of several at each cut (Q-193)
        if let [piece] = preview.pieces.as_slice() {
            let first = piece.blank_before + piece.before;
            self.ruler_along(first, piece.label.width(), Side::Top, false);
        } else {
            for PlacedPiece {
                piece, start, last, ..
            } in preview.placed()
            {
                self.ruler_along(start, piece.length(), Side::Top, !last);
            }
        }
        self.ruler_along(0, preview.length(), Side::Bottom, false);
        self.ruler_across(Side::Left);
        self.ruler_across(Side::Right);
        if self.view.magnified {
            for PlacedPiece { piece, start, .. } in preview.placed() {
                if let Some(lost) = piece.lost {
                    self.lost_line_arrows(start + lost.at);
                }
            }
        }
        let total = short_mm(preview.length(), preview.resolution.along);
        let at = (self.view.columns.1, self.view.rows.1 + 88);
        self.text(&format!("total {total} mm"), at, Anchor::Right, TOTAL, TEXT);
    }

    /// The tape of a piece with its label.
    fn piece(&mut self, PlacedPiece { piece, start, .. }: PlacedPiece<'_>) {
        let edge = self.preview.edge;
        let height = self.preview.height();
        let rows = self.view.rows;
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
        if self.view.magnified {
            // below the dots, so that they cover none of the next element
            for cut in &piece.cuts {
                self.clipped(cut, label);
            }
        }
        let stretch = self.preview.resolution.stretch();
        let share = u8::try_from(255_u32.div_ceil(stretch.max(1))).unwrap_or(u8::MAX);
        for (x, y) in piece.label.black() {
            let row = (self.row(edge + y), self.row(edge + y + 1));
            let first = self.column(label + x);
            if self.view.scale < stretch {
                // a pixel holds two dots of high resolution: gray if only one is black
                self.canvas.darken((first, first + 1), row, share);
            } else {
                let last = self.column(label + x + 1);
                self.canvas.fill((first, last), row, INK);
            }
        }
        self.blank(start, margin);
        self.blank(margin_end, end);
    }

    /// A red mark beside the dots that were cut off; `label` is the first dot of the label.
    fn clipped(&mut self, cut: &Cut, label: u32) {
        let edge = self.preview.edge;
        let (left, right) = (
            self.column(label + cut.columns.0),
            self.column(label + cut.columns.1),
        );
        let (top, bottom) = (self.row(edge + cut.rows.0), self.row(edge + cut.rows.1));
        let (columns, rows) = match cut.side {
            Edge::Top => ((left, right), (top - CLIPPED_MARK, top)),
            Edge::Bottom => ((left, right), (bottom, bottom + CLIPPED_MARK)),
            Edge::Start => ((left - CLIPPED_MARK, left), (top, bottom)),
            Edge::End => ((right, right + CLIPPED_MARK), (top, bottom)),
        };
        self.canvas.fill(columns, rows, CLIPPED);
    }

    /// The notes on the parts of the label and the lost raster lines, with lines down to them;
    /// before the scales, whose numbers cover the lines.
    fn captions(&mut self) {
        let captions = std::mem::take(&mut self.captions);
        let top = self.view.rows.0;
        for &x in &captions.lost {
            self.canvas.fill((x, x + 1), (top - 112, top), LOST);
        }
        for note in captions.notes.iter().filter(|note| note.raised) {
            let x = note.middle();
            self.canvas.fill((x, x + 1), (top - 112, top - 74), TEXT);
        }
        for note in &captions.notes {
            let row = if note.raised { top - 124 } else { top - 96 };
            self.boxed_text(&note.text, (note.middle(), row), SMALL, GROUND);
        }
        for bracket in captions.brackets {
            let row = top - 74;
            self.canvas.fill(bracket, (row - 1, row + 1), TEXT);
            for x in [bracket.0, bracket.1 - 2] {
                self.canvas.fill((x, x + 2), (row - 6, row + 7), TEXT);
            }
        }
        for (x, text) in &captions.lost_texts {
            self.text(text, (*x, top - 124), Anchor::Middle, SMALL, LOST);
        }
    }

    /// Arrows above and below the tape that point at the lost raster line, on the scales.
    fn lost_line_arrows(&mut self, at: u32) {
        let x = self.view.middle(at);
        let (top, bottom) = self.view.rows;
        for step in 0..16 {
            let half = step / 2;
            let columns = (x - half, x + half + 1);
            let (above, below) = (top - 4 - step, bottom + 4 + step);
            self.canvas.fill(columns, (above, above + 1), LOST);
            self.canvas.fill(columns, (below, below + 1), LOST);
        }
    }

    /// Hatched blank tape, magnified with its length if there is space for it.
    fn blank(&mut self, from: u32, to: u32) {
        if from == to {
            return;
        }
        let columns = (self.column(from), self.column(to));
        self.canvas.hatch(columns, self.view.rows, BLANK, HATCH);
        if !self.view.magnified {
            return;
        }
        let length = short_mm(to - from, self.preview.resolution.along);
        let text = format!("blank {length} mm");
        if self.fonts.width(&text, SMALL) + 24.0 < canvas_width(columns) {
            let middle = (
                i32::midpoint(columns.0, columns.1),
                i32::midpoint(self.view.rows.0, self.view.rows.1),
            );
            self.boxed_text(&text, middle, SMALL, BLANK);
        }
    }

    /// The box from cut to cut, with a line at every cut; dashed where it stays open.
    fn outline(&mut self) {
        let (top, bottom) = self.view.rows;
        let (left, right) = self.view.columns;
        // In original size every pixel is a dot, so the lines lie outside the tape; only a cut
        // between two labels covers a dot.
        let (over, cut) = if self.view.magnified { (2, 2) } else { (0, 1) };
        self.canvas
            .fill((left - 1, right + over), (top - 1, top + over), BOX);
        let below = (bottom + over.min(1) - over, bottom + over.max(1));
        self.canvas.fill((left - 1, right + over), below, BOX);
        self.canvas
            .fill((left - 1, left + over), (top, bottom), BOX);
        let preview = self.preview;
        for PlacedPiece {
            piece, start, last, ..
        } in preview.placed()
        {
            let column = self.column(start + piece.length());
            if preview.open_end && last {
                let mut row = top;
                while row < bottom {
                    let dash = (row, (row + 10).min(bottom));
                    self.canvas
                        .fill((column + 1 - cut, column + cut), dash, BOX);
                    row += 24;
                }
            } else {
                self.canvas
                    .fill((column - over, column + cut), (top - 8, bottom + 8), BOX);
            }
        }
    }

    /// The measures of the margins: along the tape above every label, across it at the left.
    fn measures(&mut self, placed: PlacedPiece<'_>) {
        let piece = placed.piece;
        for (from, dots, anchor) in margins(placed) {
            self.measure_along(from, dots, anchor);
        }
        if placed.first {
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
        let top = self.view.rows.0;
        let row = top - 74;
        let (a, b) = (self.column(from), self.column(from + dots));
        for x in [a, b] {
            self.canvas.fill((x, x + 1), (row, top), MEASURE);
            self.canvas
                .fill((x - 1, x + 2), (row - 9, row + 10), MEASURE);
        }
        self.canvas.fill((a, b), (row - 1, row + 2), MEASURE);
        let text = measure(dots, self.preview.resolution);
        let at = (anchored((a, b), anchor), row - 22);
        self.text(&text, at, anchor, SMALL, MEASURE);
    }

    fn measure_across(&mut self, from: u32, dots: u32) {
        if dots == 0 {
            return;
        }
        let left = self.view.columns.0;
        let column = left - 74;
        let (a, b) = (self.row(from), self.row(from + dots));
        for y in [a, b] {
            self.canvas.fill((column, left), (y, y + 1), MEASURE);
            self.canvas
                .fill((column - 9, column + 10), (y - 1, y + 2), MEASURE);
        }
        self.canvas.fill((column - 1, column + 2), (a, b), MEASURE);
        let text = format!("{} mm", short_mm(dots, self.preview.resolution.across));
        let at = (column - 14, i32::midpoint(a, b));
        self.text(&text, at, Anchor::Right, SMALL, MEASURE);
    }

    /// Columns or rows of a tick at `at`, thicker at a whole cm.
    fn tick_line(&self, at: i32, mm: i32) -> (i32, i32) {
        let before = i32::from(self.view.magnified);
        (at - before, at + 1 + i32::from(mm % 10 == 0))
    }

    /// A scale in cm with ticks for mm along the tape, from the dot `from` on. `another` scale
    /// starts where it ends.
    fn ruler_along(&mut self, from: u32, dots: u32, side: Side, another: bool) {
        let (start, end) = (self.column(from), self.column(from + dots));
        let (row, sign) = if side == Side::Top {
            (self.view.rows.0 - 3, -1)
        } else {
            (self.view.rows.1 + 3, 1)
        };
        self.canvas.fill((start, end), (row - 1, row + 1), RULER);
        for (mm, offset) in self.ticks(end - start) {
            let columns = self.tick_line(start + offset, mm);
            let other = row + sign * tick(mm);
            let rows = (row.min(other), row.max(other));
            self.canvas.fill(columns, rows, RULER);
        }
        for (mm, offset) in self.ticks(end - start).filter(|(mm, _)| mm % 10 == 0) {
            let text = if mm == 0 {
                ZERO.to_owned()
            } else {
                (mm / 10).to_string()
            };
            // no number under the 0 of the next scale
            let space = f64::from(self.fonts.width(&text, NUMBER) + self.fonts.width(ZERO, NUMBER));
            if another && start + offset + round(space / 2.0) + 8 > end {
                continue;
            }
            let at = (start + offset, row + sign * 42);
            self.boxed_text(&text, at, NUMBER, GROUND);
        }
    }

    /// The scale of the height of the tape.
    fn ruler_across(&mut self, side: Side) {
        let (top, bottom) = self.view.rows;
        let (column, sign) = if side == Side::Left {
            (self.view.columns.0 - 3, -1)
        } else {
            // beside the dashes of an open end
            let gap = if self.preview.open_end { 20 } else { 3 };
            (self.view.columns.1 + gap, 1)
        };
        self.canvas
            .fill((column - 1, column + 1), (top, bottom), RULER);
        for (mm, offset) in self.ticks(bottom - top) {
            let rows = self.tick_line(top + offset, mm);
            let other = column + sign * tick(mm);
            let columns = (column.min(other), column.max(other));
            self.canvas.fill(columns, rows, RULER);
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
        let tolerance = i32::try_from(self.view.scale).unwrap_or(1);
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
