// SPDX-License-Identifier: GPL-3.0-only
//! The place of a print command across the tape: the whole space between the margins, or with
//! `--below` a row of it (FR-OUT-06, FR-OUT-11).

use super::elements::{Element, Joint, PrintCommand};
use super::message::RenderError;
use crate::frame::Frame;
use crate::job::RowHeight;

/// Where a print command is drawn across the tape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    /// The rows of the label above and below its space.
    pub(super) margins: (u32, u32),
    /// The white rows above and below its space, which count for the quiet zone of a QR code
    /// (FR-QR-01, Q-181).
    pub(super) white: (u32, u32),
    /// The number of its row in a stack, from 0 on (FR-OUT-11).
    pub(super) row: Option<usize>,
}

/// The places of the print commands of `element`, those of `joined` after that of its base.
///
/// # Errors
/// [`RenderError::NoRoom`] and [`RenderError::NoRow`] if a row of a stack has no dot.
pub(super) fn places(
    element: &Element<'_>,
    frame: Option<&Frame>,
) -> Result<Vec<Place>, RenderError> {
    let Element { base, joined } = element;
    let below = joined.iter().filter_map(|(joint, command)| match joint {
        Joint::Below(height) => Some((*height, command)),
        Joint::Over(_) => None,
    });
    let across = base.style.resolution.across;
    let requests: Vec<Request> = below
        .map(|(height, command)| Request {
            gap: command.style.settings.row_gap.to_px(across),
            height,
        })
        .collect();
    let whole = whole(base, frame);
    if requests.is_empty() {
        let others = joined
            .iter()
            .map(|(_, command)| self::whole(command, frame));
        return Ok(std::iter::once(whole).chain(others).collect());
    }
    // the margins of the base count for the whole stack
    let (top, bottom) = whole.margins;
    let height = base.style.space(top, bottom)?;
    let rows = divide(height, &requests, across)?;
    let gap = |above: usize| requests.get(above).map(|request| request.gap);
    let place = |number: usize| {
        let (start, size) = rows.get(number).copied().unwrap_or_default();
        Place {
            margins: (top + start, bottom + height - start - size),
            white: (
                number.checked_sub(1).and_then(gap).unwrap_or(whole.white.0),
                gap(number).unwrap_or(whole.white.1),
            ),
            row: Some(number),
        }
    };
    let mut number = 0;
    let others = joined.iter().map(|(joint, _)| {
        number += usize::from(matches!(joint, Joint::Below(_)));
        place(number)
    });
    Ok(std::iter::once(place(0)).chain(others).collect())
}

/// The whole space between the margins of `command`.
fn whole(command: &PrintCommand<'_>, frame: Option<&Frame>) -> Place {
    let margins = command.style.margins_inside(frame);
    Place {
        margins,
        white: command.style.white_around(margins, frame),
        row: None,
    }
}

/// A row after the first one.
struct Request {
    /// The space above it in px.
    gap: u32,
    height: Option<RowHeight>,
}

/// The rows of a stack of `height` px, each with its first dot and its height: the first one and
/// those without a height share the rest, odd dots go to the upper ones (Q-257).
fn divide(height: u32, requests: &[Request], across: u32) -> Result<Vec<(u32, u32)>, RenderError> {
    let sum = |sizes: &mut dyn Iterator<Item = u32>| sizes.fold(0, u32::saturating_add);
    let gaps = sum(&mut requests.iter().map(|request| request.gap));
    let free = height.saturating_sub(gaps);
    let fixed = |wanted: RowHeight| match wanted {
        RowHeight::Length(length) => length.to_px(across),
        RowHeight::Percent(percent) => (free * u32::from(percent) + 50) / 100,
    };
    let wanted: Vec<Option<u32>> = std::iter::once(None)
        .chain(requests.iter().map(|request| request.height.map(fixed)))
        .collect();
    let rest = free.saturating_sub(sum(&mut wanted.iter().flatten().copied()));
    let mut sharing = 0;
    for size in &wanted {
        sharing += u32::from(size.is_none());
    }
    let mut start = 0;
    let mut shares = 0;
    let mut rows = Vec::with_capacity(wanted.len());
    let spaces = std::iter::once(0).chain(requests.iter().map(|request| request.gap));
    for (number, (size, gap)) in wanted.iter().zip(spaces).enumerate() {
        let size = size.unwrap_or_else(|| {
            shares += 1;
            rest / sharing + u32::from(shares <= rest % sharing)
        });
        if size == 0 {
            return Err(RenderError::NoRow {
                row: number + 1,
                rows: wanted.len(),
                height,
            });
        }
        rows.push((start + gap, size));
        start += gap + size;
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Length;

    /// The rows of a stack of 76 px at 180 dpi with a gap of 2 px.
    fn rows(heights: &[Option<&str>]) -> Result<Vec<(u32, u32)>, String> {
        let requests: Vec<Request> = heights
            .iter()
            .map(|height| Request {
                gap: 2,
                height: height.map(|text| RowHeight::parse(text).unwrap()),
            })
            .collect();
        divide(76, &requests, 180).map_err(|error| error.to_string())
    }

    #[test]
    fn fr_out_11_equal_rows() {
        assert_eq!(rows(&[None]).unwrap(), [(0, 37), (39, 37)]);
        // 72 px for three, 70 for four: odd dots go to the upper ones
        assert_eq!(rows(&[None, None]).unwrap(), [(0, 24), (26, 24), (52, 24)]);
        assert_eq!(
            rows(&[None, None, None]).unwrap(),
            [(0, 18), (20, 18), (40, 17), (59, 17)]
        );
    }

    #[test]
    fn fr_out_11_given_heights() {
        assert_eq!(rows(&[Some("20px")]).unwrap(), [(0, 54), (56, 20)]);
        assert_eq!(rows(&[Some("4")]).unwrap(), [(0, 46), (48, 28)]);
        // 30 % of the 74 px without the gap
        assert_eq!(rows(&[Some("30%")]).unwrap(), [(0, 52), (54, 22)]);
        assert_eq!(
            rows(&[Some("20px"), None]).unwrap(),
            [(0, 26), (28, 20), (50, 26)]
        );
        assert_eq!(rows(&[Some("73px")]).unwrap(), [(0, 1), (3, 73)]);
    }

    #[test]
    fn fr_out_11_no_dot_for_a_row() {
        let error = |row: usize, rows: usize| {
            Err(format!(
                "--below leaves no dot for row {row} of {rows} on a height of 76 px"
            ))
        };
        assert_eq!(rows(&[Some("74px")]), error(1, 2));
        assert_eq!(rows(&[Some("1400px")]), error(1, 2));
        assert_eq!(rows(&[Some("60%"), Some("60%")]), error(1, 3));
        // one dot left for two rows
        assert_eq!(rows(&[Some("71px"), None]), error(3, 3));
        // 1 % of 38 px
        let requests = [Request {
            gap: 38,
            height: Some(RowHeight::Percent(1)),
        }];
        let height = divide(76, &requests, 180).map_err(|error| error.to_string());
        assert_eq!(height, error(2, 2));
        // more gap than height
        let gap = Length::mm(20).to_px(180);
        let requests = [Request { gap, height: None }];
        let height = divide(76, &requests, 180).map_err(|error| error.to_string());
        assert_eq!(height, error(1, 2));
    }
}
