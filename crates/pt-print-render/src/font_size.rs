// SPDX-License-Identifier: GPL-3.0-only
//! Font sizes in points with up to two decimal places: `--font-size`, the configuration key
//! `font-size` and the automatic font size (FR-CLI-02, FR-CFG-02, FR-TXT-04, M9.11, Q-129).

use std::fmt;

/// Hundredths of a point per point.
const CENTI_PT_PER_PT: u32 = 100;

/// A font size in hundredths of a point (`8.5` → 850); 0 means automatic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontSize(u32);

impl FontSize {
    /// Automatic font size (`--font-size 0`, the default).
    pub const AUTOMATIC: Self = Self(0);

    /// Largest size that can be given: 144 pt (FR-CLI-02, Q-129 (2)).
    pub const MAX: Self = Self::points(144);

    /// `n` whole points.
    pub const fn points(n: u32) -> Self {
        Self(n * CENTI_PT_PER_PT)
    }

    /// `n` hundredths of a point.
    pub const fn centi_points(n: u32) -> Self {
        Self(n)
    }

    /// The size in hundredths of a point.
    pub const fn as_centi_points(self) -> u32 {
        self.0
    }

    /// Whether the size is chosen automatically (0).
    pub const fn is_automatic(self) -> bool {
        self.0 == 0
    }

    /// The size in points.
    pub fn as_points(self) -> f64 {
        f64::from(self.0) / f64::from(CENTI_PT_PER_PT)
    }

    /// Parses `8`, `8.5`, `8,25` or `0` (automatic): digits with an optional decimal separator
    /// `.` or `,` and up to two decimal places, without sign, unit or spaces; 0 or 0.01–144.
    ///
    /// ```
    /// use pt_print_render::FontSize;
    ///
    /// assert_eq!(FontSize::parse("8,5"), Some(FontSize::centi_points(850)));
    /// assert_eq!(FontSize::parse("0"), Some(FontSize::AUTOMATIC));
    /// assert_eq!(FontSize::parse("8.555"), None);
    /// assert_eq!(FontSize::parse("145"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        hundredths(text).map(Self).filter(|size| *size <= Self::MAX)
    }

    /// The size from a number of the configuration file (TOML integer or float).
    pub fn from_number(number: f64) -> Option<Self> {
        hundredths_of_number(number, Self::MAX.0).map(Self)
    }

    /// The pixel size at `dpi`: `points · dpi / 72`.
    pub fn to_px(self, dpi: u32) -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        let px = (f64::from(self.0) * f64::from(dpi) / f64::from(72 * CENTI_PT_PER_PT)) as f32;
        px
    }
}

impl fmt::Display for FontSize {
    /// `8`, `8.5`, `8.25`: `.` as decimal separator, without trailing zeros (FR-TXT-04).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, fraction) = (self.0 / CENTI_PT_PER_PT, self.0 % CENTI_PT_PER_PT);
        match fraction {
            0 => write!(f, "{whole}"),
            _ if fraction % 10 == 0 => write!(f, "{whole}.{}", fraction / 10),
            _ => write!(f, "{whole}.{fraction:02}"),
        }
    }
}

/// A decimal number in hundredths: digits with an optional decimal separator `.` or `,` and up
/// to two decimal places, without sign, unit or spaces (FR-CLI-02, M9.11; also `--line-spacing`,
/// FR-TXT-07).
pub(crate) fn hundredths(text: &str) -> Option<u32> {
    let (whole, fraction) = match text.find(['.', ',']) {
        Some(at) => (&text[..at], digits(&text[at + 1..])?),
        None => (text, "0"),
    };
    if fraction.len() > 2 {
        return None;
    }
    let whole: u32 = digits(whole)?.parse().ok()?;
    let fraction: u32 = format!("{fraction:0<2}").parse().ok()?;
    whole.checked_mul(100)?.checked_add(fraction)
}

/// A number of the configuration file (TOML integer or float) in hundredths, 0 to `max`; `None`
/// with more than two decimal places.
pub(crate) fn hundredths_of_number(number: f64, max: u32) -> Option<u32> {
    let centi = number * 100.0;
    let rounded = centi.round();
    if !(0.0..=f64::from(max)).contains(&rounded) || (centi - rounded).abs() > 1e-6 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(rounded as u32)
}

/// `text` if it is a non-empty run of ASCII digits.
fn digits(text: &str) -> Option<&str> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_txt_04_parse() {
        for (text, centi) in [
            ("0", 0),
            ("8", 800),
            ("8.5", 850),
            ("8,5", 850),
            ("8.25", 825),
            ("08.50", 850),
            ("0.01", 1),
            ("144", 14_400),
            ("144.00", 14_400),
        ] {
            assert_eq!(FontSize::parse(text), Some(FontSize(centi)), "{text}");
        }
        for text in [
            "",
            ".",
            "8.",
            ".5",
            "8.555",
            "-8",
            "+8",
            "8pt",
            " 8",
            "8 ",
            "8,5,0",
            "1e1",
            "144.01",
            "145",
            "99999999999",
        ] {
            assert_eq!(FontSize::parse(text), None, "{text}");
        }
    }

    #[test]
    fn fr_cfg_02_from_number() {
        assert_eq!(FontSize::from_number(0.0), Some(FontSize::AUTOMATIC));
        assert_eq!(FontSize::from_number(8.0), Some(FontSize(800)));
        assert_eq!(FontSize::from_number(8.5), Some(FontSize(850)));
        assert_eq!(FontSize::from_number(8.25), Some(FontSize(825)));
        assert_eq!(FontSize::from_number(0.1), Some(FontSize(10)));
        assert_eq!(FontSize::from_number(144.0), Some(FontSize::MAX));
        for number in [8.125, -1.0, 144.01, f64::NAN, f64::INFINITY] {
            assert_eq!(FontSize::from_number(number), None, "{number}");
        }
    }

    #[test]
    fn fr_txt_04_display_and_px() {
        let shown: Vec<String> = [800, 850, 825, 805, 1]
            .map(|centi| FontSize(centi).to_string())
            .to_vec();
        assert_eq!(shown, ["8", "8.5", "8.25", "8.05", "0.01"]);
        assert!((FontSize::points(8).to_px(180) - 20.0).abs() < f32::EPSILON);
        assert!((FontSize(850).to_px(180) - 21.25).abs() < f32::EPSILON);
        assert!((FontSize::points(9).to_px(180) - 22.5).abs() < f32::EPSILON);
    }
}
