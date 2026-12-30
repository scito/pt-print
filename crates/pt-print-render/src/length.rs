// SPDX-License-Identifier: GPL-3.0-only
//! Lengths in millimetres, centimetres or pixels, as every option with a length takes them
//! (FR-CLI-13, Q-94): one ([`Length`]) or one for each end ([`Ends`]).

use std::fmt;
use std::ops::RangeInclusive;

/// Millimetres per inch.
pub const MM_PER_INCH: f64 = 25.4;

/// Hundredths of a millimetre per inch.
const CENTI_MM_PER_INCH: u64 = 2540;

/// `px` dots at `dpi` in millimetres.
///
/// ```
/// assert!((pt_print_render::px_to_mm(180, 360) - 12.7).abs() < 1e-9);
/// ```
pub fn px_to_mm(px: impl Into<f64>, dpi: u32) -> f64 {
    px.into() * MM_PER_INCH / f64::from(dpi.max(1))
}

/// Dots per millimetre at `dpi`.
pub fn px_per_mm(dpi: u32) -> f64 {
    f64::from(dpi) / MM_PER_INCH
}

/// `12.3 mm (87 px)`: a length in both units (Q-97).
///
/// ```
/// assert_eq!(pt_print_render::mm_and_px(87, 180), "12.3 mm (87 px)");
/// ```
pub fn mm_and_px(px: u32, dpi: u32) -> String {
    format!("{:.1} mm ({px} px)", px_to_mm(px, dpi))
}

/// `dots` at `dpi` in mm with one decimal, without `.0`, as the preview shows lengths of tape.
pub fn short_mm(dots: impl Into<f64>, dpi: u32) -> String {
    let text = format!("{:.1}", px_to_mm(dots, dpi));
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

/// A length as given: millimetres with up to two decimal places, or pixels (dots).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// Hundredths of a millimetre (`2.5` → 250).
    CentiMm(u32),
    /// Pixels at the render or printer resolution.
    Px(u32),
}

impl Length {
    /// `n` whole millimetres.
    pub const fn mm(n: u32) -> Self {
        Self::CentiMm(n * 100)
    }

    /// Parses `10`, `2.5`, `2,25`, `10mm`, `1.5cm` or `30px` (unit in any case, no space); without
    /// a unit millimetres. Millimetres take up to two decimal places after `.` or `,`, centimetres
    /// three (Q-200), pixels none.
    ///
    /// ```
    /// use pt_print_render::Length;
    ///
    /// assert_eq!(Length::parse("2,5"), Some(Length::CentiMm(250)));
    /// assert_eq!(Length::parse("1.5cm"), Some(Length::mm(15)));
    /// assert_eq!(Length::parse("30PX"), Some(Length::Px(30)));
    /// assert_eq!(Length::parse("2.555"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        let lower = text.to_ascii_lowercase();
        if let Some(number) = lower.strip_suffix("px") {
            return digits(number)?.parse().ok().map(Self::Px);
        }
        // Decimal places down to a hundredth of a millimetre.
        let (number, places) = match lower.strip_suffix("cm") {
            Some(number) => (number, 3),
            None => (lower.strip_suffix("mm").unwrap_or(&lower), 2),
        };
        let (whole, fraction) = match number.find(['.', ',']) {
            Some(at) => (&number[..at], digits(&number[at + 1..])?),
            None => (number, "0"),
        };
        if fraction.len() > places {
            return None;
        }
        let whole: u32 = digits(whole)?.parse().ok()?;
        let fraction: u32 = format!("{fraction:0<places$}").parse().ok()?;
        whole
            .checked_mul(if places == 3 { 1000 } else { 100 })?
            .checked_add(fraction)
            .map(Self::CentiMm)
    }

    /// The length in pixels at `dpi`: `round(mm · dpi / 25.4)`.
    pub fn to_px(self, dpi: u32) -> u32 {
        match self {
            Self::Px(px) => px,
            Self::CentiMm(centi) => {
                let px =
                    (u64::from(centi) * u64::from(dpi) + CENTI_MM_PER_INCH / 2) / CENTI_MM_PER_INCH;
                u32::try_from(px).unwrap_or(u32::MAX)
            }
        }
    }

    /// The length in dots at `dpi`, not rounded.
    pub(crate) fn to_exact_px(self, dpi: u32) -> f64 {
        match self {
            Self::Px(px) => f64::from(px),
            Self::CentiMm(centi) => f64::from(centi) / 100.0 * px_per_mm(dpi),
        }
    }

    /// Whether the length lies in `centi_mm` (hundredths of a millimetre) or `px`, whichever is
    /// its unit.
    pub fn within(self, centi_mm: &RangeInclusive<u32>, px: &RangeInclusive<u32>) -> bool {
        match self {
            Self::Px(n) => px.contains(&n),
            Self::CentiMm(centi) => centi_mm.contains(&centi),
        }
    }
}

impl fmt::Display for Length {
    /// `2.5mm`, `2.25mm`, `10mm`, `30px`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Px(px) => write!(f, "{px}px"),
            Self::CentiMm(centi) => {
                let (whole, fraction) = (centi / 100, centi % 100);
                match fraction {
                    0 => write!(f, "{whole}mm"),
                    _ if fraction % 10 == 0 => write!(f, "{whole}.{}mm", fraction / 10),
                    _ => write!(f, "{whole}.{fraction:02}mm"),
                }
            }
        }
    }
}

/// The two ends of a margin (FR-CLI-13, Q-142): `--margin` before and after the label,
/// `--vmargin` at the top and bottom edge. One value applies to both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ends {
    /// Before the label, or at the top edge.
    pub first: Length,
    /// After the label, or at the bottom edge.
    pub second: Length,
}

impl Ends {
    /// The same length at both ends.
    pub const fn both(length: Length) -> Self {
        Self {
            first: length,
            second: length,
        }
    }

    /// Parses `<length>` or `<length>:<length>` (Q-142).
    ///
    /// ```
    /// use pt_print_render::{Ends, Length};
    ///
    /// assert_eq!(Ends::parse("2"), Some(Ends::both(Length::mm(2))));
    /// assert_eq!(
    ///     Ends::parse("3mm:14px"),
    ///     Some(Ends { first: Length::mm(3), second: Length::Px(14) })
    /// );
    /// assert_eq!(Ends::parse("1:2:3"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        match text.split_once(':') {
            Some((first, second)) => Some(Self {
                first: Length::parse(first)?,
                second: Length::parse(second)?,
            }),
            None => Length::parse(text).map(Self::both),
        }
    }

    /// Whether both lengths lie in the ranges of [`Length::within`].
    pub fn within(self, centi_mm: &RangeInclusive<u32>, px: &RangeInclusive<u32>) -> bool {
        self.first.within(centi_mm, px) && self.second.within(centi_mm, px)
    }

    /// Both lengths in pixels at `dpi`.
    pub fn to_px(self, dpi: u32) -> (u32, u32) {
        (self.first.to_px(dpi), self.second.to_px(dpi))
    }
}

impl Default for Ends {
    /// No margin.
    fn default() -> Self {
        Self::both(Length::Px(0))
    }
}

impl fmt::Display for Ends {
    /// `2mm`, or `3mm:14px` for two different ends.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.second {
            write!(f, "{}", self.first)
        } else {
            write!(f, "{}:{}", self.first, self.second)
        }
    }
}

/// `text` if it is a non-empty run of ASCII digits.
fn digits(text: &str) -> Option<&str> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    proptest::proptest! {
        /// Dots in mm and back are the same dots, as far as hundredths of a millimetre can tell
        /// dots apart.
        #[test]
        fn fr_cli_13_there_and_back(px in 0_u32..100_000, dpi in 100_u32..=720) {
            let centi = crate::numeric::round_u32(px_to_mm(px, dpi) * 100.0);
            proptest::prop_assert_eq!(Length::CentiMm(centi).to_px(dpi), px);
        }
    }

    #[test]
    fn fr_cli_13_parse() {
        for (text, length) in [
            ("10", Length::mm(10)),
            ("10mm", Length::mm(10)),
            ("10MM", Length::mm(10)),
            ("2.5", Length::CentiMm(250)),
            ("2,5mm", Length::CentiMm(250)),
            ("2.25", Length::CentiMm(225)),
            ("0.05", Length::CentiMm(5)),
            ("007", Length::mm(7)),
            ("1cm", Length::mm(10)),
            ("1.5CM", Length::mm(15)),
            ("0,05cm", Length::CentiMm(50)),
            ("1.234cm", Length::CentiMm(1234)),
            ("30px", Length::Px(30)),
            ("30Px", Length::Px(30)),
        ] {
            assert_eq!(Length::parse(text), Some(length), "{text}");
        }
        for text in [
            "",
            "mm",
            "px",
            "2.",
            ".5",
            "2.555",
            "2.5px",
            "-3",
            "+3",
            "3 mm",
            " 3",
            "cm",
            "3 cm",
            "1.2345cm",
            "3cmm",
            "99999999cm",
            "2,5,0",
            "1e3",
            "3pxmm",
            "99999999999",
        ] {
            assert_eq!(Length::parse(text), None, "{text}");
        }
    }

    #[test]
    fn fr_cli_13_to_px() {
        assert_eq!(Length::mm(2).to_px(180), 14);
        assert_eq!(Length::mm(127).to_px(180), 900);
        assert_eq!(Length::CentiMm(250).to_px(180), 18); // 17.7
        assert_eq!(Length::CentiMm(250).to_px(360), 35); // 35.4
        assert_eq!(Length::mm(1).to_px(300), 12); // 11.8
        assert_eq!(Length::Px(30).to_px(360), 30);
        assert_eq!(Length::CentiMm(1).to_px(180), 0);
    }

    #[test]
    fn fr_cli_13_within_and_display() {
        let range = |length: Length| length.within(&(200..=12_700), &(14..=900));
        assert!(range(Length::mm(2)) && range(Length::CentiMm(12_700)) && range(Length::Px(14)));
        assert!(!range(Length::CentiMm(199)) && !range(Length::CentiMm(12_701)));
        assert!(!range(Length::Px(13)) && !range(Length::Px(901)));
        let shown: Vec<String> = [
            Length::mm(10),
            Length::CentiMm(250),
            Length::CentiMm(225),
            Length::Px(3),
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(shown, ["10mm", "2.5mm", "2.25mm", "3px"]);
    }
}
