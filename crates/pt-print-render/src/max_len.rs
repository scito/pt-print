// SPDX-License-Identifier: GPL-3.0-only
//! `--max-length` and `--fixed-length` for text blocks (FR-LAY-02, FR-LAY-04, M11.7, M11.8, Q-133
//! (2), Q-144, Q-145): the automatic font size is reduced until the block is at most that long;
//! with `--fixed-length` the block is then padded to exactly that length.

use crate::bitmap::Bitmap;
use crate::compose::{Attempt, Context, LabelStyle, RenderError, text_block};
use crate::font_size::FontSize;
use crate::length::Length;
use crate::line::{Line, first_text};
use crate::resolution::Resolution;
use crate::settings::JobSettings;
use crate::size_search;
use crate::text::{Align, Excess, LengthLimit, Rendered, TextError};

/// Range of `--max-length` and `--fixed-length` (FR-LAY-01, Q-130 (4), Q-145 (1)): 1–1000 mm in
/// hundredths of a millimetre.
const RANGE_CENTI_MM: std::ops::RangeInclusive<u32> = 100..=100_000;

/// Range of `--max-length` in px: up to the maximum label length at 360 dpi (FR-PRN-06).
const RANGE_PX: std::ops::RangeInclusive<u32> = 1..=14_172;

/// The resolution of [`RANGE_PX`].
const RANGE_PX_DPI: u64 = 360;

/// Whether `length` is a valid `--max-length` or `--fixed-length` (FR-LAY-01).
pub fn max_len_in_range(length: Length) -> bool {
    length.within(&RANGE_CENTI_MM, &RANGE_PX)
}

/// `length` along the label in dots at `dpi`, at most the maximum label length: 1000 mm are 7087
/// dots at 180 dpi, one more than a printer prints (FR-LAY-01, FR-PRN-06). A length in px stays as
/// given.
pub(crate) fn label_px(length: Length, dpi: u32) -> u32 {
    let px = length.to_px(dpi);
    match length {
        Length::Px(_) => px,
        Length::CentiMm(_) => {
            let most = u64::from(*RANGE_PX.end()) * u64::from(dpi) / RANGE_PX_DPI;
            px.min(u32::try_from(most).unwrap_or(u32::MAX))
        }
    }
}

/// The result of [`fit`]: the block, or the last attempt, which is still too long.
pub(crate) type Fitted = Result<Rendered, Attempt<Rendered>>;

/// The length of a text block along the label (FR-LAY-02, FR-LAY-04).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limit {
    pub length: Length,
    /// Where it comes from, for messages.
    pub source: LengthLimit,
    /// Whether the block is exactly that long, not at most.
    pub fixed: bool,
    /// Dots of the label for each dot of the block, see [`Limit::before_stretch`].
    pub stretch: u32,
}

impl Limit {
    /// `--max-length` or `--fixed-length`, which exclude each other (V32).
    pub fn of(settings: &JobSettings) -> Option<Self> {
        let at_most = settings.max_len.map(|length| Self {
            length,
            source: LengthLimit::MaxLen,
            fixed: false,
            stretch: 1,
        });
        at_most.or(settings.fixed_len.map(|length| Self {
            length,
            source: LengthLimit::FixedLen,
            fixed: true,
            stretch: 1,
        }))
    }

    /// The same limit for a block that is not padded to it.
    pub fn at_most(self) -> Self {
        Self {
            fixed: false,
            ..self
        }
    }

    /// The same limit for a block that is rendered at the dpi across the tape and stretched along
    /// it after turning, in high resolution to twice its length (FR-PRN-07): dots and dpi are then
    /// those of the block, a length in px stays one of the label.
    pub fn before_stretch(self, resolution: Resolution) -> Self {
        Self {
            stretch: resolution.stretch(),
            ..self
        }
    }

    /// The limit in dots of a block with this `dpi`.
    pub fn to_px(self, dpi: u32) -> u32 {
        label_px(self.length, dpi.saturating_mul(self.stretch)) / self.stretch
    }

    /// The error for a block of `length` px at `dpi` along the label.
    pub fn too_long(self, lines: &[Line], length: u32, dpi: u32) -> TextError {
        TextError::TooLong {
            line: first_text(lines),
            excess: self.excess(length, dpi),
        }
    }

    /// A `length` in px at `dpi` that is longer than the limit.
    pub fn excess(self, length: u32, dpi: u32) -> Excess {
        Excess {
            length: length.saturating_mul(self.stretch),
            limit: self.source,
            max: self.length,
            dpi: dpi.saturating_mul(self.stretch),
        }
    }
}

/// Renders a text block and keeps it within `limit`: at most that long (FR-LAY-02), or padded by
/// `-a` to exactly that length (FR-LAY-04).
///
/// # Errors
/// As [`fit`].
pub(crate) fn within_length(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    limit: Option<Limit>,
) -> Result<Rendered, RenderError> {
    let render = |context: &mut Context<'_>, style: &LabelStyle| {
        text_block(context, lines, style, limit, false)
    };
    let Some(limit) = limit else {
        return render(context, style);
    };
    let max_px = limit.to_px(style.resolution.along);
    let block = match fit(context, style, max_px, render)? {
        Ok(block) => block,
        Err(attempt) => too_long(context, attempt, lines, style, limit)?,
    };
    Ok(if limit.fixed {
        block.map(|bitmap| fit_to(&bitmap, max_px, style.align()))
    } else {
        block
    })
}

/// Renders a text block with `render`, at most `max_px` long.
///
/// The automatic font size is the largest size
/// of the search grid (FR-TXT-04, FR-LAY-03) at which the block also is at most `limit`
/// long: from a size that is too long down in whole points, then up in tenths, each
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
    mut render: impl FnMut(&mut Context<'_>, &LabelStyle) -> Result<Rendered, RenderError>,
) -> Result<Fitted, RenderError> {
    let mut attempt = |context: &mut Context<'_>, max_font_size: Option<FontSize>| {
        let limited = style.with_max_size(max_font_size);
        context.attempt(|context| render(context, &limited))
    };
    let fits = |attempt: &Attempt<Rendered>| attempt.value.bitmap.width() <= max_px;
    let first = attempt(context, style.settings.max_font_size)?;
    if fits(&first) {
        return Ok(Ok(context.keep(first)));
    }
    // no chosen size: every line has a fixed one
    let Some(chosen) = first.value.size else {
        return Ok(Err(first));
    };
    let min = style.settings.min_size();
    let mut attempt = |size| attempt(context, Some(size));
    // down from the size chosen without the limit, or from a little above the one estimated from
    // its length, if that is too long as well: large sizes are slow to render
    let width = first.value.bitmap.width();
    let guess = size_search::above(chosen.in_proportion(max_px, width), min);
    let from = if guess < chosen && !fits(&attempt(guess)?) {
        guess
    } else {
        chosen
    };
    let fitted = size_search::downwards(from, min, attempt, fits)?;
    Ok(fitted.map(|best| context.keep(best)))
}

/// [`TextError::TooLong`], with `-f` a warning and the block clipped (FR-LAY-02, FR-CLI-14).
fn too_long(
    context: &mut Context<'_>,
    attempt: Attempt<Rendered>,
    lines: &[Line],
    style: &LabelStyle,
    limit: Limit,
) -> Result<Rendered, RenderError> {
    let max_px = limit.to_px(style.resolution.along);
    let block = context.keep(attempt);
    let dpi = style.resolution.along;
    context.tolerate(limit.too_long(lines, block.bitmap.width(), dpi))?;
    Ok(block.map(|bitmap| fit_to(&bitmap, max_px, style.align())))
}

/// `bitmap` with exactly `length` columns, placed by `align` (FR-LAY-02, FR-LAY-04): longer ones
/// are cut at their end with `left`, at their start with `right`, evenly on both sides with
/// `center`; shorter ones are padded with white after the block with `left`, before it with
/// `right`, on both sides with `center`. An odd column is cut or added at the end.
pub(crate) fn fit_to(bitmap: &Bitmap, length: u32, align: Align) -> Bitmap {
    let difference = i64::from(length) - i64::from(bitmap.width());
    // where the block starts in the result; negative: cut at its start
    bitmap.placed(length, bitmap.height(), align.offset(difference), 0)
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
    fn fr_lay_01_1000_mm_can_be_printed() {
        // the maxima of FR-PRN-06: 7086 · dpi / 180, rounded down
        for (dpi, most) in [(180, 7086), (203, 7991), (360, 14_172), (720, 28_344)] {
            assert_eq!(label_px(Length::mm(1000), dpi), most, "{dpi}");
            assert_eq!(label_px(Length::mm(999), dpi), Length::mm(999).to_px(dpi));
        }
        // px as given
        assert_eq!(label_px(Length::Px(7087), 180), 7087);
    }

    #[test]
    fn fr_prn_07_limit_before_the_stretch() {
        let high = Resolution::high(180);
        let limit = |length| {
            Limit {
                length,
                source: LengthLimit::MaxLen,
                fixed: false,
                stretch: 1,
            }
            .before_stretch(high)
        };
        // half of the dots of the label, rounded down: 283 dots at 360 dpi for 20 mm
        for (length, px) in [
            (Length::Px(200), 100),
            (Length::Px(201), 100),
            (Length::mm(20), 141),
        ] {
            assert_eq!(limit(length).to_px(high.across), px, "{length:?}");
        }
        // messages name the dots of the label
        let excess = limit(Length::Px(200)).excess(120, high.across);
        assert_eq!((excess.length, excess.dpi), (240, 360));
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
