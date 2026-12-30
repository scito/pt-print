// SPDX-License-Identifier: GPL-3.0-only
//! Rounding to whole numbers and to single precision in one place (D9): positions and sizes in
//! dots, far below the limits of the types. A value outside of them becomes the nearest limit.

/// Rounded to the nearest whole number, halves away from 0; negative numbers become 0.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn round_u32(value: impl Into<f64>) -> u32 {
    value.into().round() as u32
}

/// Rounded to the nearest whole number, halves away from 0.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn round_i32(value: impl Into<f64>) -> i32 {
    value.into().round() as i32
}

/// Rounded to the nearest whole number, halves away from 0.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn round_i64(value: impl Into<f64>) -> i64 {
    value.into().round() as i64
}

/// In single precision, as the font libraries calculate.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn single(value: impl Into<f64>) -> f32 {
    value.into() as f32
}

/// A size as a number of dots; a negative one is empty.
pub(crate) fn extent(value: impl Into<i64>) -> u32 {
    u32::try_from(value.into().max(0)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_10_rounding_at_the_limits() {
        assert_eq!((round_u32(2.5), round_u32(2.4_f32)), (3, 2));
        assert_eq!((round_u32(-1.0), round_u32(1e12)), (0, u32::MAX));
        assert_eq!((round_i32(-2.5_f32), round_i32(-1e12)), (-3, i32::MIN));
        assert_eq!(round_i64(-0.5), -1);
        assert_eq!(single(0.5), 0.5_f32);
        assert_eq!((extent(-1), extent(7_i32)), (0, 7));
        assert_eq!(extent(i64::MAX), u32::MAX);
    }
}
