// SPDX-License-Identifier: GPL-3.0-only
//! The grid of the automatic font sizes and the ways to search it (FR-TXT-04, FR-LAY-03, M9.11):
//! whole points above the smallest size, then tenths of a point. All ways find the same size if
//! every size below one that fits also fits; they differ in how many sizes they try.

use std::convert::Infallible;

use crate::font_size::FontSize;

/// First stage: one point, in hundredths.
const POINT: u32 = FontSize::points(1).as_centi_points();

/// Second stage: 0.1 pt.
const TENTH: u32 = 10;

/// The largest size from `min` to `max` that `fits`, found upwards point by point, as the C
/// version does: the size before the first one that does not fit. `None` if not even `min` fits.
pub(crate) fn upwards(
    min: FontSize,
    max: FontSize,
    mut fits: impl FnMut(FontSize) -> bool,
) -> Option<FontSize> {
    let mut fits = |size: u32| size <= max.as_centi_points() && fits(FontSize::centi_points(size));
    let mut size = min.as_centi_points();
    if !fits(size) {
        return None;
    }
    while fits(size + POINT) {
        size += POINT;
    }
    Some(tenths(size, fits))
}

/// As [`upwards`], but by bisection: for sizes that are slow to measure.
pub(crate) fn by_bisection(
    min: FontSize,
    max: FontSize,
    mut fits: impl FnMut(FontSize) -> bool,
) -> Option<FontSize> {
    let mut fits = |size: u32| size <= max.as_centi_points() && fits(FontSize::centi_points(size));
    let min = min.as_centi_points();
    if !fits(min) {
        return None;
    }
    // whole points above the minimum: `low` fits, `high` does not
    let size = |points: u32| min.saturating_add(points.saturating_mul(POINT));
    let (mut low, mut high) = (0, 8);
    while fits(size(high)) {
        (low, high) = (high, high * 2);
    }
    while high - low > 1 {
        let middle = low.midpoint(high);
        if fits(size(middle)) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(tenths(size(low), fits))
}

/// The second stage: the largest of `whole` and the nine tenths above it.
fn tenths(whole: u32, mut fits: impl FnMut(u32) -> bool) -> FontSize {
    let Ok((size, _)) = refined(
        (whole, true),
        whole + POINT,
        |size| Ok::<_, Infallible>(fits(size)),
        |fits| *fits,
    );
    FontSize::centi_points(size)
}

/// The attempt at the largest size below `from`, down to `min`, for which `fits`; downwards for
/// attempts that are rendered whole, if the size is near `from`. `Err` with the attempt at `min` if
/// that does not fit either.
///
/// # Errors
/// The first error of an attempt.
pub(crate) fn downwards<T, E>(
    from: FontSize,
    min: FontSize,
    mut attempt: impl FnMut(FontSize) -> Result<T, E>,
    fits: impl Fn(&T) -> bool,
) -> Result<Result<T, T>, E> {
    let mut attempt = |size: u32| attempt(FontSize::centi_points(size));
    let min = min.as_centi_points();
    let mut too_large = from.as_centi_points();
    loop {
        let size = too_large.saturating_sub(POINT).max(min);
        let next = attempt(size)?;
        if fits(&next) {
            let (_, best) = refined((size, next), too_large, attempt, fits)?;
            return Ok(Ok(best));
        }
        if size == min {
            return Ok(Err(next));
        }
        too_large = size;
    }
}

/// Tenths up from the attempt `found`, as long as they are below `too_large` and fit.
fn refined<T, E>(
    found: (u32, T),
    too_large: u32,
    mut attempt: impl FnMut(u32) -> Result<T, E>,
    fits: impl Fn(&T) -> bool,
) -> Result<(u32, T), E> {
    let (mut size, mut best) = found;
    while size + TENTH < too_large {
        let next = attempt(size + TENTH)?;
        if !fits(&next) {
            break;
        }
        (size, best) = (size + TENTH, next);
    }
    Ok((size, best))
}

/// The next smaller size, 0.1 pt less; `None` below `min` (`--min-font-size`).
pub(crate) fn smaller(size: FontSize, min: FontSize) -> Option<FontSize> {
    let next = size.as_centi_points().checked_sub(TENTH)?;
    (next >= min.as_centi_points()).then_some(FontSize::centi_points(next))
}

/// A size of the grid a little above `estimate`, from which [`downwards`] finds the size fast.
pub(crate) fn above(estimate: FontSize, min: FontSize) -> FontSize {
    /// The ink width grows almost in proportion to the size.
    const MARGIN: u32 = 2 * POINT;

    let min = min.as_centi_points();
    let whole = min + estimate.as_centi_points().saturating_sub(min) / POINT * POINT;
    FontSize::centi_points(whole.saturating_add(MARGIN))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        /// The size found fits, the next one of the grid does not, whichever way it is found.
        #[test]
        fn fr_txt_04_all_ways_find_the_largest_size(
            min in 1_u32..2_000,
            limit in 0_u32..15_000,
            max in 1_u32..15_000,
            above in 1_u32..300,
        ) {
            let (min, max) = (FontSize::centi_points(min), FontSize::centi_points(max));
            let fits = |size: FontSize| size.as_centi_points() <= limit;
            let found = upwards(min, max, fits);
            prop_assert_eq!(by_bisection(min, max, fits), found);
            let Some(found) = found else {
                prop_assert!(min > max || !fits(min));
                return Ok(());
            };
            let next = FontSize::centi_points(found.as_centi_points() + TENTH);
            prop_assert!(found >= min && found <= max && fits(found));
            prop_assert!(next > max || !fits(next));
            prop_assert_eq!((found.as_centi_points() - min.as_centi_points()) % TENTH, 0);
            // from any size of the grid that is too large
            let fits = |size: &FontSize| *size <= found;
            let from = FontSize::centi_points(found.as_centi_points() + above * TENTH);
            let down = downwards(from, min, Ok::<_, Infallible>, fits);
            prop_assert_eq!(down, Ok(Ok(found)));
        }

        #[test]
        fn fr_lay_02_smallest_size_does_not_fit(min in 1_u32..2_000, above in 1_u32..300) {
            let min = FontSize::centi_points(min);
            let from = FontSize::centi_points(min.as_centi_points() + above * TENTH);
            let down = downwards(from, min, Ok::<_, Infallible>, |_| false);
            prop_assert_eq!(down, Ok(Err(min)));
        }
    }

    #[test]
    fn fr_txt_04_smaller_and_above() {
        let points = FontSize::points;
        assert_eq!(
            smaller(points(5), points(4)),
            Some(FontSize::centi_points(490))
        );
        assert_eq!(smaller(points(4), points(4)), None);
        assert_eq!(above(FontSize::centi_points(950), points(4)), points(11));
        assert_eq!(above(points(2), points(4)), points(6));
    }
}
