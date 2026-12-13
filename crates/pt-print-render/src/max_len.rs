// SPDX-License-Identifier: GPL-3.0-only
//! `--max-len` for text blocks without a layout mode (FR-LAY-02, M11.7, Q-133 (2), Q-144): the
//! automatic font size is reduced until the block is at most that long.

use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::length::Length;
use crate::text::{Align, TextError, TextEvent};
use crate::vertical::Vertical;

/// One point in hundredths.
const POINT: u32 = 100;

/// One step of the second stage of the search: 0.1 pt (FR-TXT-04).
const TENTH: u32 = 10;

/// Range of `--max-len` (FR-LAY-01, Q-130 (4)): 1–1000 mm in hundredths of a millimetre.
const RANGE_CENTI_MM: std::ops::RangeInclusive<u32> = 100..=100_000;

/// Range of `--max-len` in px: up to the maximum label length at 360 dpi (FR-PRN-06).
const RANGE_PX: std::ops::RangeInclusive<u32> = 1..=14_172;

/// Whether `length` is a valid `--max-len` (FR-LAY-01).
pub fn max_len_in_range(length: Length) -> bool {
    length.within(&RANGE_CENTI_MM, &RANGE_PX)
}

/// A rendered attempt and the events it gave.
type Attempt = (Bitmap, Vec<RenderEvent>);

/// Renders a text block with `render` and keeps it within `--max-len` (FR-LAY-02).
///
/// Without `--max-len` this is `render`. Otherwise the automatic font size is the largest size
/// of the search grid (FR-TXT-04, FR-LAY-03) at which the block also is at most `--max-len`
/// long: from the size chosen without the limit down in whole points, then up in tenths, each
/// as a render with `--max-font-size` at that size, so the grid and the rules of FR-TXT-07 stay
/// the same. Only the events of the last render are kept.
///
/// # Errors
/// The errors of `render` (the height comes first, Q-144 (5)), and [`TextError::TooLong`] if
/// the block is too long even at `--min-font-size` or with `--font-size`; with `-f` a warning
/// and the block clipped by `-a` (FR-CLI-14).
pub(crate) fn within_max_len(
    context: &mut Context<'_>,
    lines: &[String],
    style: &LabelStyle,
    mut render: impl FnMut(&mut Context<'_>, &LabelStyle) -> Result<Bitmap, RenderError>,
) -> Result<Bitmap, RenderError> {
    let Some(max_len) = style.vertical.max_len else {
        return render(context, style);
    };
    let max_px = max_len.to_px(style.resolution.along);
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
        return Ok(keep(context, first));
    }
    let Some(chosen) = chosen_size(&first.1).filter(|_| style.font_size.is_automatic()) else {
        return too_long(context, first, lines, style, max_len);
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
            return too_long(context, next, lines, style, max_len);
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
    Ok(keep(context, best))
}

/// The automatic size an attempt chose.
fn chosen_size(events: &[RenderEvent]) -> Option<FontSize> {
    events.iter().rev().find_map(|event| match event {
        RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
        _ => None,
    })
}

/// The bitmap of `attempt`, with its events.
fn keep(context: &mut Context<'_>, attempt: Attempt) -> Bitmap {
    let (bitmap, events) = attempt;
    context.events.extend(events);
    bitmap
}

/// [`TextError::TooLong`], with `-f` a warning and the block clipped (FR-LAY-02, FR-CLI-14).
fn too_long(
    context: &mut Context<'_>,
    attempt: Attempt,
    lines: &[String],
    style: &LabelStyle,
    max_len: Length,
) -> Result<Bitmap, RenderError> {
    let max_px = max_len.to_px(style.resolution.along);
    let (bitmap, events) = attempt;
    context.events.extend(events);
    let error = TextError::TooLong {
        line: lines.first().cloned().unwrap_or_default(),
        length: bitmap.width(),
        max_len,
        max_px,
        dpi: style.resolution.along,
    };
    if !style.force {
        return Err(error.into());
    }
    context
        .events
        .push(RenderEvent::Text(TextEvent::Forced(error)));
    Ok(clip(&bitmap, max_px, style.align))
}

/// `bitmap` cut to `length` columns: at its end with `left`, at its start with `right`, evenly
/// on both sides with `center` (an odd column at the end).
fn clip(bitmap: &Bitmap, length: u32, align: Align) -> Bitmap {
    let excess = bitmap.width().saturating_sub(length);
    let start = match align {
        Align::Left => 0,
        Align::Center => excess / 2,
        Align::Right => excess,
    };
    let mut clipped = Bitmap::new(bitmap.width() - excess, bitmap.height());
    for y in 0..clipped.height() {
        for x in 0..clipped.width() {
            if bitmap.get(start + x, y) {
                clipped.set(x, y, true);
            }
        }
    }
    clipped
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
        assert_eq!(row(&clip(&bitmap, 2, Align::Left)), [true, false]);
        assert_eq!(row(&clip(&bitmap, 2, Align::Right)), [false, true]);
        // 3 columns too many: one at the start, two at the end
        assert_eq!(row(&clip(&bitmap, 2, Align::Center)), [false, true]);
        assert_eq!(row(&clip(&bitmap, 9, Align::Left)).len(), 5);
    }
}
