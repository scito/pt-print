// SPDX-License-Identifier: GPL-3.0-only
//! The texts above the magnified label (FR-PRV-01, M13.7, Q-201): the notes on its parts, e.g.
//! font sizes, beside the measures of the margins, and the lost raster lines one row higher. What
//! has no place there goes to the header.

use super::canvas::{Anchor, Fonts, round};
use super::{SMALL, TapePreview, View, anchored, margin_anchors, measure};
use crate::length::short_mm;

/// Free space in px between two texts.
const GAP: i32 = 10;

/// Length in px of the third line of the header from which on further notes are left out, so that
/// the image stays below [`super::MAX_LENGTH`].
const MAX_HEADER: f32 = 15_000.0;

/// Free space in px at both ends of a bracket.
const INSET: i32 = 3;

/// A note with its place.
#[derive(Debug)]
pub(super) struct Placed {
    /// The columns of the part of the label in the image.
    columns: (i32, i32),
    /// The text.
    pub text: String,
    /// One row higher, as there is no space beside the others.
    pub raised: bool,
}

impl Placed {
    /// The middle of the part and of the text.
    pub fn middle(&self) -> i32 {
        i32::midpoint(self.columns.0, self.columns.1)
    }
}

/// All texts above the magnified label, in columns of the image.
#[derive(Debug, Default)]
pub(super) struct Captions {
    /// The notes above the label.
    pub notes: Vec<Placed>,
    /// The extent of every part with a note, also of one in the header.
    pub brackets: Vec<(i32, i32)>,
    /// The lost raster lines.
    pub lost: Vec<i32>,
    /// The texts on them, where they do not overlap.
    pub lost_texts: Vec<(i32, String)>,
    /// The notes for the header, with their place on the scale at the bottom.
    header: Vec<String>,
}

/// The columns that texts of a row take.
#[derive(Default)]
struct Row(Vec<(i32, i32)>);

impl Row {
    /// Takes the columns if they are free.
    fn take(&mut self, (from, to): (i32, i32)) -> bool {
        let free = self
            .0
            .iter()
            .all(|&(start, end)| to + GAP <= start || end + GAP <= from);
        if free {
            self.0.push((from, to));
        }
        free
    }
}

impl Captions {
    pub fn new(preview: &TapePreview, view: &View, fonts: &Fonts) -> Self {
        let width = |text: &str| round(f64::from(fonts.width(text, SMALL)));
        let around = |x: i32, text: &str| (x - width(text) / 2, x + width(text) / 2);
        let mut captions = Self::default();
        let (mut lower, mut upper) = (Row::default(), Row::default());
        // each with the first dot of the part, for the header
        let mut notes: Vec<(u32, Placed)> = Vec::new();
        let mut start = 0;
        for (index, piece) in preview.pieces.iter().enumerate() {
            let label = start + piece.blank_before + piece.before;
            let end = label + piece.label.width();
            let anchors = margin_anchors(index == 0, index + 1 == preview.pieces.len());
            for (from, dots, anchor) in [
                (label - piece.before, piece.before, anchors.0),
                (end, piece.after, anchors.1),
            ] {
                if dots == 0 {
                    continue;
                }
                let margin = (view.column(from), view.column(from + dots));
                let text = width(&measure(dots, preview.resolution));
                let x = anchored(margin, anchor);
                let (left, right) = match anchor {
                    Anchor::Left => (x, x + text),
                    Anchor::Middle => (x - text / 2, x + text / 2),
                    Anchor::Right => (x - text, x),
                };
                lower.0.push((margin.0.min(left), margin.1.max(right)));
            }
            if let Some(lost) = piece.lost {
                let x = view.middle(start + lost.at);
                let lines = if lost.count == 1 { "line" } else { "lines" };
                let text = format!("auto cut: about {} {lines} lost", lost.count);
                captions.lost.push(x);
                if upper.take(around(x, &text)) {
                    captions.lost_texts.push((x, text));
                }
            }
            for note in &piece.notes {
                let from = label + note.columns.0;
                let placed = Placed {
                    columns: (view.column(from), view.column(label + note.columns.1)),
                    text: note.text.clone(),
                    raised: false,
                };
                let (left, right) = placed.columns;
                let inset = if right - left > 4 * INSET { INSET } else { 0 };
                captions.brackets.push((left + inset, right - inset));
                notes.push((from, placed));
            }
            start += piece.length();
        }
        // first the texts that fit above their own part
        let (fitting, wide): (Vec<_>, Vec<_>) = notes
            .into_iter()
            .partition(|(_, note)| width(&note.text) <= note.columns.1 - note.columns.0);
        for (from, mut note) in fitting.into_iter().chain(wide) {
            let columns = around(note.middle(), &note.text);
            if !lower.take(columns) {
                if !upper.take(columns) {
                    let place = short_mm(from, preview.resolution.along);
                    captions
                        .header
                        .push(format!("at {place} mm: {}", note.text));
                    continue;
                }
                note.raised = true;
            }
            captions.notes.push(note);
        }
        captions
    }

    /// The third line of the header: `contents` and the notes without a place above the label.
    pub fn header(&self, contents: &str, fonts: &Fonts) -> String {
        let mut line = contents.to_owned();
        for note in &self.header {
            let separator = if line.is_empty() { "" } else { " · " };
            if fonts.width(&line, SMALL) > MAX_HEADER {
                line.push_str(" · …");
                break;
            }
            line.push_str(separator);
            line.push_str(note);
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitmap::Bitmap;
    use crate::preview::{LostLine, Note, ORIGINAL_TOP, Piece};
    use crate::resolution::Resolution;

    /// The texts above a label of 300 dots at 4 px per dot with 14 dots margin; `true`: raised.
    fn captions(
        notes: &[(u32, u32, &str)],
        lost: Option<u32>,
    ) -> (Vec<(String, bool)>, Captions, Fonts) {
        let piece = Piece {
            label: Bitmap::new(300, 76),
            vmargins: Vec::new(),
            blank_before: 0,
            before: 14,
            after: 14,
            blank_after: 0,
            cuts: Vec::new(),
            lost: lost.map(|at| LostLine { at, count: 1 }),
            notes: notes
                .iter()
                .map(|&(from, to, text)| Note {
                    columns: (from, to),
                    text: text.to_owned(),
                })
                .collect(),
        };
        let preview = TapePreview {
            title: String::new(),
            details: String::new(),
            contents: String::new(),
            warning: None,
            resolution: Resolution::square(180),
            edge: 4,
            pieces: vec![piece],
            open_end: false,
        };
        let fonts = Fonts::new();
        let captions = Captions::new(
            &preview,
            &View::new(&preview, 4, ORIGINAL_TOP, true),
            &fonts,
        );
        let above = captions.notes.iter();
        let above = above.map(|note| (note.text.clone(), note.raised)).collect();
        (above, captions, fonts)
    }

    fn texts(notes: &[(&str, bool)]) -> Vec<(String, bool)> {
        notes
            .iter()
            .map(|&(text, raised)| (text.to_owned(), raised))
            .collect()
    }

    #[test]
    fn q_201_wide_enough_parts() {
        let (above, captions, fonts) = captions(&[(0, 150, "14.3 pt"), (150, 300, "9 pt")], None);
        assert_eq!(above, texts(&[("14.3 pt", false), ("9 pt", false)]));
        // 190 px to the left of the box, 14 dots margin, a gap between the brackets
        assert_eq!(captions.brackets, [(249, 843), (849, 1443)]);
        assert_eq!(captions.header("tape", &fonts), "tape");
    }

    #[test]
    fn q_201_narrow_parts() {
        // the text goes beyond a narrow part if there is space
        let (above, _, _) = captions(&[(100, 105, "14.3 pt")], None);
        assert_eq!(above, texts(&[("14.3 pt", false)]));
        // otherwise one row higher, then to the header with its place
        let notes = [
            (100, 105, "14.3 pt"),
            (105, 110, "9 pt"),
            (110, 115, "7 pt"),
        ];
        let (above, captions_, fonts) = captions(&notes, None);
        assert_eq!(above, texts(&[("14.3 pt", false), ("9 pt", true)]));
        assert_eq!(captions_.header("tape", &fonts), "tape · at 17.5 mm: 7 pt");
        assert_eq!(captions_.header("", &fonts), "at 17.5 mm: 7 pt");
        // the ones that fit come first
        let (above, _, _) = captions(&[(95, 100, "14.3 pt"), (100, 200, "9 pt")], None);
        assert_eq!(above, texts(&[("9 pt", false), ("14.3 pt", false)]));
        // not over the measures of the margins
        let (above, _, _) = captions(&[(0, 5, "14.3 pt")], None);
        assert_eq!(above, texts(&[("14.3 pt", true)]));
    }

    #[test]
    fn q_201_not_over_the_lost_line() {
        // the dot 161 of the piece is the dot 147 of the label; its text is in the upper row
        let notes = [(140, 145, "14.3 pt"), (145, 150, "9 pt")];
        let (above, captions, fonts) = captions(&notes, Some(161));
        assert_eq!(above, texts(&[("14.3 pt", false)]));
        assert_eq!(captions.header("", &fonts), "at 22.4 mm: 9 pt");
        assert_eq!(captions.lost_texts.len(), 1);
    }
}
