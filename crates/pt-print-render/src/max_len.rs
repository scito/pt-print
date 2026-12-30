// SPDX-License-Identifier: GPL-3.0-only
//! `--max-length` and `--fixed-length` for text blocks (FR-LAY-02, FR-LAY-04, M11.7, M11.8, Q-133 (2),
//! Q-144, Q-145): the automatic font size is reduced until the block is at most that long; with
//! `--fixed-length` the block is then padded to exactly that length.

use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::length::Length;
use crate::line::{Line, first_text};
use crate::text::{Align, TextError, TextEvent};
use crate::vertical::Vertical;

/// One point in hundredths.
const POINT: u32 = 100;

/// One step of the second stage of the search: 0.1 pt (FR-TXT-04).
const TENTH: u32 = 10;

/// Range of `--max-length` and `--fixed-length` (FR-LAY-01, Q-130 (4), Q-145 (1)): 1–1000 mm in hundredths of a millimetre.
const RANGE_CENTI_MM: std::ops::RangeInclusive<u32> = 100..=100_000;

/// Range of `--max-length` in px: up to the maximum label length at 360 dpi (FR-PRN-06).
const RANGE_PX: std::ops::RangeInclusive<u32> = 1..=14_172;

/// Whether `length` is a valid `--max-length` or `--fixed-length` (FR-LAY-01).
pub fn max_len_in_range(length: Length) -> bool {
    length.within(&RANGE_CENTI_MM, &RANGE_PX)
}

/// A rendered attempt and the events it gave.
pub(crate) type Attempt = (Bitmap, Vec<RenderEvent>);

/// The result of [`fit`]: the block, or the last attempt, which is still too long.
pub(crate) type Fitted = Result<Bitmap, Attempt>;

/// The length limit of a text block: the option and its value.
#[derive(Debug, Clone, Copy)]
struct Limit {
    option: &'static str,
    length: Length,
}

/// Renders a text block with `render` and keeps it within `--max-length` (FR-LAY-02) or
/// `--fixed-length` (FR-LAY-04), which then pads it to exactly that length by `-a`.
///
/// # Errors
/// As [`fit`].
pub(crate) fn within_length(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    mut render: impl FnMut(&mut Context<'_>, &LabelStyle) -> Result<Bitmap, RenderError>,
) -> Result<Bitmap, RenderError> {
    let vertical = &style.vertical;
    let (limit, fixed) = match (vertical.max_len, vertical.fixed_len) {
        (Some(length), _) => (
            Limit {
                option: "max-length",
                length,
            },
            false,
        ),
        (None, Some(length)) => (
            Limit {
                option: "fixed-length",
                length,
            },
            true,
        ),
        (None, None) => return render(context, style),
    };
    let max_px = limit.length.to_px(style.resolution.along);
    let bitmap = match fit(context, style, max_px, render)? {
        Ok(bitmap) => bitmap,
        Err(attempt) => too_long(context, attempt, lines, style, limit)?,
    };
    Ok(if fixed {
        fit_to(
            &bitmap,
            limit.length.to_px(style.resolution.along),
            style.align(),
        )
    } else {
        bitmap
    })
}

/// Renders a text block with `render`, at most `max_px` long.
///
/// The automatic font size is the largest size
/// of the search grid (FR-TXT-04, FR-LAY-03) at which the block also is at most `limit`
/// long: from the size chosen without the limit down in whole points, then up in tenths, each
/// as a render with `--max-font-size` at that size, so the grid and the rules of FR-TXT-07 stay
/// the same. Only the events of the last render are kept.
///
/// The last attempt (its events not kept yet) if the block is too long even at
/// `--min-font-size` or with `--font-size`.
///
/// # Errors
/// The errors of `render` (the height comes first, Q-144 (5)).
pub(crate) fn fit(
    context: &mut Context<'_>,
    style: &LabelStyle,
    max_px: u32,
    mut render: impl FnMut(&mut Context<'_>, &LabelStyle) -> Result<Bitmap, RenderError>,
) -> Result<Fitted, RenderError> {
    let mut attempt = |context: &mut Context<'_>, max_font_size: Option<FontSize>| {
        let limited = LabelStyle {
            vertical: Vertical {
                max_font_size,
                ..style.vertical
            },
            ..style.clone()
        };
        let saved = std::mem::take(context.events);
        let result = render(context, &limited);
        let events = std::mem::replace(context.events, saved);
        match result {
            Ok(bitmap) => Ok((bitmap, events)),
            Err(error) => {
                context.events.extend(events);
                Err(error)
            }
        }
    };
    let fits = |attempt: &Attempt| attempt.0.width() <= max_px;
    let first = attempt(context, style.vertical.max_font_size)?;
    if fits(&first) {
        return Ok(Ok(keep(context, first)));
    }
    // no chosen size: every line has a fixed one
    let Some(chosen) = chosen_size(&first.1) else {
        return Ok(Err(first));
    };
    let min = style.vertical.min_size().as_centi_points();
    // whole points down from the size chosen without the limit
    let mut too_large = chosen.as_centi_points();
    let mut cap = too_large;
    let (mut size, mut best) = loop {
        cap = cap.saturating_sub(POINT).max(min);
        let next = attempt(context, Some(FontSize::centi_points(cap)))?;
        if fits(&next) {
            break (cap, next);
        }
        if cap == min {
            return Ok(Err(next));
        }
        too_large = cap;
    };
    // then tenths up, below the smallest size that was too long
    while size + TENTH < too_large {
        let next = attempt(context, Some(FontSize::centi_points(size + TENTH)))?;
        if !fits(&next) {
            break;
        }
        size += TENTH;
        best = next;
    }
    Ok(Ok(keep(context, best)))
}

/// The automatic size an attempt chose.
pub(crate) fn chosen_size(events: &[RenderEvent]) -> Option<FontSize> {
    events.iter().rev().find_map(|event| match event {
        RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
        _ => None,
    })
}

/// The bitmap of `attempt`, with its events.
pub(crate) fn keep(context: &mut Context<'_>, attempt: Attempt) -> Bitmap {
    let (bitmap, events) = attempt;
    context.events.extend(events);
    bitmap
}

/// [`TextError::TooLong`], with `-f` a warning and the block clipped (FR-LAY-02, FR-CLI-14).
fn too_long(
    context: &mut Context<'_>,
    attempt: Attempt,
    lines: &[Line],
    style: &LabelStyle,
    limit: Limit,
) -> Result<Bitmap, RenderError> {
    let max_px = limit.length.to_px(style.resolution.along);
    let (bitmap, events) = attempt;
    context.events.extend(events);
    let error = TextError::TooLong {
        line: first_text(lines),
        option: limit.option,
        length: bitmap.width(),
        max_len: limit.length,
        max_px,
        dpi: style.resolution.along,
    };
    if !style.force {
        return Err(error.into());
    }
    context
        .events
        .push(RenderEvent::Text(TextEvent::Forced(error)));
    Ok(fit_to(&bitmap, max_px, style.align()))
}

/// `bitmap` with exactly `length` columns, placed by `align` (FR-LAY-02, FR-LAY-04): longer ones
/// are cut at their end with `left`, at their start with `right`, evenly on both sides with
/// `center`; shorter ones are padded with white after the block with `left`, before it with
/// `right`, on both sides with `center`. An odd column is cut or added at the end.
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation
)]
pub(crate) fn fit_to(bitmap: &Bitmap, length: u32, align: Align) -> Bitmap {
    let difference = i64::from(length) - i64::from(bitmap.width());
    // where the block starts in the result; negative: cut at its start
    let offset = match align {
        Align::Left => 0,
        Align::Center => difference / 2,
        Align::Right => difference,
    };
    let mut fitted = Bitmap::new(length, bitmap.height());
    for y in 0..bitmap.height() {
        for x in 0..bitmap.width() {
            let target = i64::from(x) + offset;
            if bitmap.get(x, y) && (0..i64::from(length)).contains(&target) {
                fitted.set(target as u32, y, true);
            }
        }
    }
    fitted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_lay_01_range_and_conversion() {
        assert!(max_len_in_range(Length::mm(1)) && max_len_in_range(Length::mm(1000)));
        assert!(
            !max_len_in_range(Length::CentiMm(99)) && !max_len_in_range(Length::CentiMm(100_001))
        );
        assert!(max_len_in_range(Length::Px(1)) && max_len_in_range(Length::Px(14_172)));
        assert!(!max_len_in_range(Length::Px(0)) && !max_len_in_range(Length::Px(14_173)));
        // along the tape: twice the dots with --high-resolution; px unchanged
        assert_eq!(Length::mm(20).to_px(180), 142);
        assert_eq!(Length::mm(20).to_px(360), 283);
        assert_eq!(Length::Px(300).to_px(360), 300);
    }

    #[test]
    fn fr_lay_02_clip_by_align() {
        let mut bitmap = Bitmap::new(5, 1);
        for x in [0, 2, 4] {
            bitmap.set(x, 0, true);
        }
        let row = |b: &Bitmap| (0..b.width()).map(|x| b.get(x, 0)).collect::<Vec<_>>();
        assert_eq!(row(&fit_to(&bitmap, 2, Align::Left)), [true, false]);
        assert_eq!(row(&fit_to(&bitmap, 2, Align::Right)), [false, true]);
        // 3 columns too many: one at the start, two at the end
        assert_eq!(row(&fit_to(&bitmap, 2, Align::Center)), [false, true]);
        assert_eq!(row(&fit_to(&bitmap, 5, Align::Left)).len(), 5);
    }

    #[test]
    fn fr_lay_04_pad_by_align() {
        // Q-145 (4): an odd white column at the end
        let mut bitmap = Bitmap::new(2, 1);
        bitmap.set(0, 0, true);
        bitmap.set(1, 0, true);
        let row = |b: &Bitmap| (0..b.width()).map(|x| b.get(x, 0)).collect::<Vec<_>>();
        assert_eq!(
            row(&fit_to(&bitmap, 5, Align::Left)),
            [true, true, false, false, false]
        );
        assert_eq!(
            row(&fit_to(&bitmap, 5, Align::Right)),
            [false, false, false, true, true]
        );
        assert_eq!(
            row(&fit_to(&bitmap, 5, Align::Center)),
            [false, true, true, false, false]
        );
    }
}
