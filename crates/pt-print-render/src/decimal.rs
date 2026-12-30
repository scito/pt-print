// SPDX-License-Identifier: GPL-3.0-only
//! Decimal numbers as the options take them, without floating point: font sizes, line spacing and
//! lengths (FR-CLI-02, FR-CLI-13, FR-TXT-07), in hundredths.

use std::fmt;

use crate::numeric::round_u32;

/// Hundredths per whole.
pub(crate) const HUNDRED: u32 = 100;

/// A decimal number in units of the last of `places` decimal places (`1.5` with two places →
/// 150): digits with an optional decimal separator `.` or `,` and up to `places` decimal places,
/// without sign, unit or spaces.
pub(crate) fn parse(text: &str, places: usize) -> Option<u32> {
    let (whole, fraction) = match text.find(['.', ',']) {
        Some(at) => (&text[..at], digits(&text[at + 1..])?),
        None => (text, "0"),
    };
    if fraction.len() > places {
        return None;
    }
    let units = 10_u32.checked_pow(u32::try_from(places).ok()?)?;
    let whole: u32 = digits(whole)?.parse().ok()?;
    let fraction: u32 = format!("{fraction:0<places$}").parse().ok()?;
    whole.checked_mul(units)?.checked_add(fraction)
}

/// [`parse`] with two places: a number in hundredths.
pub(crate) fn hundredths(text: &str) -> Option<u32> {
    parse(text, 2)
}

/// A number of the configuration file (TOML integer or float) in hundredths, 0 to `max`; `None`
/// with more than two decimal places.
pub(crate) fn hundredths_of_number(number: f64, max: u32) -> Option<u32> {
    let centi = number * f64::from(HUNDRED);
    let rounded = centi.round();
    if !(0.0..=f64::from(max)).contains(&rounded) || (centi - rounded).abs() > 1e-6 {
        return None;
    }
    Some(round_u32(rounded))
}

/// `text` if it is a non-empty run of ASCII digits.
pub(crate) fn digits(text: &str) -> Option<&str> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then_some(text)
}

/// Shows a number in hundredths as `8`, `8.5` or `8.25`: `.` as decimal separator, without
/// trailing zeros.
pub(crate) struct Hundredths(pub(crate) u32);

impl fmt::Display for Hundredths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, fraction) = (self.0 / HUNDRED, self.0 % HUNDRED);
        match fraction {
            0 => write!(f, "{whole}"),
            _ if fraction % 10 == 0 => write!(f, "{whole}.{}", fraction / 10),
            _ => write!(f, "{whole}.{fraction:02}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// What is shown is read back as the same number, also with a comma and as a number of the
        /// configuration file (FR-CLI-02, FR-CLI-13, FR-TXT-07).
        #[test]
        fn fr_cli_13_hundredths_there_and_back(centi: u32) {
            let shown = Hundredths(centi).to_string();
            prop_assert_eq!(hundredths(&shown), Some(centi));
            prop_assert_eq!(hundredths(&shown.replace('.', ",")), Some(centi));
            let small = centi % 100_000;
            prop_assert_eq!(hundredths_of_number(f64::from(small) / 100.0, 100_000), Some(small));
        }

        /// Any text: digits, at most one separator between digits, at most `places` places.
        #[test]
        fn fr_cli_13_only_decimal_numbers(text in "[0-9.,+ -]{0,7}", places in 1_usize..4) {
            let normal = text.replace(',', ".");
            let (whole, fraction) = normal.split_once('.').unwrap_or((&normal, "0"));
            let valid = digits(whole).is_some()
                && digits(fraction).is_some()
                && fraction.len() <= places;
            prop_assert_eq!(parse(&text, places).is_some(), valid);
        }
    }

    #[test]
    fn fr_cli_13_too_large() {
        assert_eq!(hundredths("42949672.95"), Some(u32::MAX));
        assert_eq!(hundredths("42949672.96"), None);
        assert_eq!(hundredths("99999999999"), None);
    }
}
