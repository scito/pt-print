// SPDX-License-Identifier: GPL-3.0-only
//! What a label contains, for the preview (FR-PRV-01, M13.7, Q-192): font sizes, modules of QR
//! codes and the places where `-f` cut something off (FR-CLI-14).

use crate::bitmap::Bitmap;
use crate::compose::{RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::settings::{JobSettings, LayoutMode, Rotation};
use crate::text::{Align, TextError, TextEvent};
use crate::vertical::{Angle, VAlign, VBox};

/// A side of an element of the label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// The upper edge of the tape.
    Top,
    /// The lower edge of the tape.
    Bottom,
    /// The start of the label.
    Start,
    /// The end of the label.
    End,
}

/// Black dots at a side of an element that go on beyond it, but were cut off (`-f`). Dots of
/// the label without overlap, from the first to after the last one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    /// Where the rest was cut off.
    pub side: Side,
    /// The columns of the dots.
    pub columns: (u32, u32),
    /// The rows of the dots.
    pub rows: (u32, u32),
}

/// A size of an element of the label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Size {
    /// The font sizes of a text block in the order of its lines, each once (Q-214).
    Font(Vec<FontSize>),
    /// Dots per module of a QR code, across the tape.
    QrModule(u32),
}

/// What a label or an element of it contains.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Contents {
    /// The sizes of the text blocks and QR codes in the order of their print commands, also after
    /// `--mirror` (Q-262), with the columns of the element: the first and the one after the last.
    pub sizes: Vec<((u32, u32), Size)>,
    /// Whether something was cut off (`-f`).
    pub clipped: bool,
    /// Where, if black dots reach the cut; not known for flag labels.
    pub cuts: Vec<Cut>,
}

impl Contents {
    /// Adds the contents of a part that starts at the column `start`.
    pub(crate) fn append(&mut self, part: Self, start: u32) {
        let moved = |(from, to): (u32, u32)| (from + start, to + start);
        let sizes = part.sizes.into_iter();
        self.sizes
            .extend(sizes.map(|(columns, size)| (moved(columns), size)));
        self.clipped |= part.clipped;
        self.cuts.extend(part.cuts.into_iter().map(|cut| Cut {
            columns: moved(cut.columns),
            ..cut
        }));
    }

    /// The contents of the label `width` columns long after `--mirror`.
    pub(crate) fn mirrored(mut self, width: u32) -> Self {
        let mirrored =
            |(from, to): (u32, u32)| (width.saturating_sub(to), width.saturating_sub(from));
        for (columns, _) in &mut self.sizes {
            *columns = mirrored(*columns);
        }
        for cut in &mut self.cuts {
            cut.columns = mirrored(cut.columns);
            cut.side = match cut.side {
                Side::Start => Side::End,
                Side::End => Side::Start,
                side => side,
            };
        }
        self
    }
}

/// What rendering a job says about itself besides its events.
#[derive(Debug, Clone, Default)]
pub(crate) struct Notes {
    /// Dots per module of a QR code.
    pub qr_module: Option<u32>,
    /// The sides where an image or a drawing was cut off.
    pub sides: Vec<Side>,
}

/// The contents of one job from its `image`, black on white, and the `events` of rendering it;
/// `margins` are the rows above and below the space it was rendered into.
pub(crate) fn of_job(
    settings: &JobSettings,
    align: Align,
    image: &Bitmap,
    margins: (u32, u32),
    events: &[RenderEvent],
    notes: Notes,
) -> Contents {
    let columns = (0, image.width());
    let module = notes.qr_module.map(|px| (columns, Size::QrModule(px)));
    let mut contents = Contents {
        sizes: module.into_iter().collect(),
        clipped: !notes.sides.is_empty(),
        ..Contents::default()
    };
    let mut sides = notes.sides;
    let mut font_sizes: Vec<FontSize> = Vec::new();
    for event in events {
        match event {
            RenderEvent::Text(
                TextEvent::ChoosingFontSize(size) | TextEvent::SettingFontSize(size),
            ) if !font_sizes.contains(size) => font_sizes.push(*size),
            RenderEvent::Forced(RenderError::Text(error)) => {
                if let Some(cut) = text_sides(error, settings, align) {
                    contents.clipped = true;
                    sides.extend(cut);
                }
            }
            _ => {}
        }
    }
    if !font_sizes.is_empty() {
        contents.sizes.push((columns, Size::Font(font_sizes)));
    }
    sides.sort_unstable();
    sides.dedup();
    for side in sides {
        contents.cuts.extend(cuts(image, side, margins));
    }
    contents
}

/// The sides where a text block with this error was cut off; `None` if the error cuts nothing.
fn text_sides(error: &TextError, settings: &JobSettings, align: Align) -> Option<Vec<Side>> {
    let across = match error {
        TextError::TooLarge { .. } => true,
        TextError::TooLong { .. } | TextError::WordTooLong { .. } => false,
        _ => return None,
    };
    // the block before it is turned: rows cut by --valign, columns by -a
    let rows = match settings.valign {
        // with these boxes ink can go beyond both edges
        _ if matches!(settings.vbox, VBox::Font | VBox::Cap) => vec![Side::Top, Side::Bottom],
        VAlign::Center => vec![Side::Top, Side::Bottom],
        VAlign::Top => vec![Side::Bottom],
        VAlign::Bottom => vec![Side::Top],
    };
    let columns = match align {
        Align::Left => vec![Side::End],
        Align::Center => vec![Side::Start, Side::End],
        Align::Right => vec![Side::Start],
    };
    let turn =
        |sides: Vec<Side>, angle| sides.into_iter().map(|side| turned(side, angle)).collect();
    Some(match settings.layout_mode() {
        LayoutMode::Normal if across => rows,
        LayoutMode::Normal => columns,
        LayoutMode::Rotated(Rotation { angle, .. }) => {
            // after a quarter turn the columns of the block lie across the tape, its rows along it
            let cut_rows = match angle {
                Angle::Half => across,
                Angle::Quarter | Angle::ThreeQuarters => !across,
            };
            turn(if cut_rows { rows } else { columns }, angle)
        }
        // -a places the letters of a column along the label, --valign the columns across it
        LayoutMode::Vertical(angle) => match (across, angle) {
            (true, _) => rows,
            (false, Angle::ThreeQuarters) => turn(columns, Angle::Half),
            (false, Angle::Quarter | Angle::Half) => columns,
        },
        // the halves are cut inside of the label
        LayoutMode::Flag { .. } => Vec::new(),
    })
}

/// The side of the label where a side of a block lies after it was turned.
fn turned(side: Side, angle: Angle) -> Side {
    // clockwise from the top; a quarter turn is counterclockwise, three quarters are clockwise
    let around = [Side::Top, Side::End, Side::Bottom, Side::Start];
    let steps = match angle {
        Angle::Quarter => 3,
        Angle::Half => 2,
        Angle::ThreeQuarters => 1,
    };
    let from = around.iter().position(|&other| other == side);
    let to = from.and_then(|from| around.get((from + steps) % around.len()));
    to.copied().unwrap_or(side)
}

/// The runs of black dots along a side of `image`, inside its `margins`.
fn cuts(image: &Bitmap, side: Side, (top, bottom): (u32, u32)) -> Vec<Cut> {
    let width = image.width();
    let rows_end = image.height().saturating_sub(bottom);
    if width == 0 || rows_end <= top {
        return Vec::new();
    }
    let cut = |(from, to): (u32, u32)| match side {
        Side::Top => ((from, to), (top, top + 1)),
        Side::Bottom => ((from, to), (rows_end - 1, rows_end)),
        Side::Start => ((0, 1), (from, to)),
        Side::End => ((width - 1, width), (from, to)),
    };
    let (range, black): (_, &dyn Fn(u32) -> bool) = match side {
        Side::Top => (0..width, &|x| image.get(x, top)),
        Side::Bottom => (0..width, &|x| image.get(x, rows_end - 1)),
        Side::Start => (top..rows_end, &|y| image.get(0, y)),
        Side::End => (top..rows_end, &|y| image.get(width - 1, y)),
    };
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for at in range.filter(|&at| black(at)) {
        match runs.last_mut() {
            Some((_, end)) if *end == at => *end += 1,
            _ => runs.push((at, at + 1)),
        }
    }
    runs.into_iter()
        .map(|run| {
            let (columns, rows) = cut(run);
            Cut {
                side,
                columns,
                rows,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Length;
    use crate::text::{Excess, LengthLimit};

    /// The columns are mirrored, the order stays that of the print commands (Q-262).
    #[test]
    fn fr_prv_01_sizes_after_mirror() {
        let contents = Contents {
            sizes: vec![((40, 60), Size::QrModule(3)), ((0, 90), Size::QrModule(2))],
            ..Contents::default()
        };
        let sizes = contents.mirrored(100).sizes;
        let mirrored = [
            ((40, 60), Size::QrModule(3)),
            ((10, 100), Size::QrModule(2)),
        ];
        assert_eq!(sizes, mirrored);
    }

    #[test]
    fn fr_prv_01_sides_of_a_turned_block() {
        let start = |angle| turned(Side::Start, angle);
        let top = |angle| turned(Side::Top, angle);
        // counterclockwise the start of the text is at the bottom, its first line at the start
        assert_eq!(
            (start(Angle::Quarter), top(Angle::Quarter)),
            (Side::Bottom, Side::Start)
        );
        assert_eq!(
            (start(Angle::Half), top(Angle::Half)),
            (Side::End, Side::Bottom)
        );
        let clockwise = Angle::ThreeQuarters;
        assert_eq!((start(clockwise), top(clockwise)), (Side::Top, Side::End));
    }

    #[test]
    fn fr_prv_01_sides_that_a_text_loses() {
        let too_large = TextError::TooLarge {
            size: FontSize::points(40),
            lines: 1,
        };
        let too_long = TextError::TooLong {
            line: String::new(),
            excess: Excess {
                length: 2,
                limit: LengthLimit::HalfFlag,
                max: Length::Px(1),
                dpi: 180,
            },
        };
        let lost = |error, settings: JobSettings| text_sides(error, &settings, Align::Left);
        let top = JobSettings {
            valign: VAlign::Top,
            ..JobSettings::default()
        };
        assert_eq!(
            lost(&too_large, JobSettings::default()),
            Some(vec![Side::Top, Side::Bottom])
        );
        assert_eq!(lost(&too_large, top.clone()), Some(vec![Side::Bottom]));
        assert_eq!(lost(&too_long, top.clone()), Some(vec![Side::End]));
        // -r: across the tape lies the length of the text
        let rotated = JobSettings {
            rotate: true,
            angle: Angle::Quarter,
            ..top.clone()
        };
        assert_eq!(lost(&too_large, rotated.clone()), Some(vec![Side::Top]));
        assert_eq!(lost(&too_long, rotated), Some(vec![Side::End]));
        // --vertical: -a goes along the label, from its end with 270 degrees
        let upright = JobSettings {
            upright: true,
            angle: Angle::Quarter,
            ..top.clone()
        };
        assert_eq!(lost(&too_large, upright.clone()), Some(vec![Side::Bottom]));
        assert_eq!(lost(&too_long, upright.clone()), Some(vec![Side::End]));
        let other = JobSettings {
            angle: Angle::ThreeQuarters,
            ..upright
        };
        assert_eq!(lost(&too_long, other), Some(vec![Side::Start]));
        // overlapping lines lose nothing
        let overlap = TextError::LinesOverlap {
            first: 1,
            second: 2,
        };
        assert_eq!(lost(&overlap, top), None);
    }
}
