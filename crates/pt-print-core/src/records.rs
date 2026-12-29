// SPDX-License-Identifier: GPL-3.0-only
//! Series of labels: one label per record, with the values of the record in place of the
//! placeholders `{name}` (FR-EXT-08, Q-223, Q-224).

use std::cell::Cell;
use std::path::PathBuf;

use pt_print_render::{Job, Special, special_part};

/// The placeholder for the number of `--sequence`.
const NUMBER: &str = "n";

/// Most records without `-f`.
pub(crate) const MAX_RECORDS: u64 = 1000;

/// Most digits of a number of `--sequence`.
const MAX_DIGITS: usize = 18;

/// The numbers of `--sequence <from>:<to>[:<step>]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sequence {
    from: u64,
    to: u64,
    step: u64,
    /// Minimum number of digits, from the leading zeros.
    digits: usize,
}

impl Sequence {
    /// Parses `1:24`, `01:24`, `24:1` or `10:100:10`: numbers without a sign, a step of at least
    /// 1; `None` for anything else.
    ///
    /// ```
    /// use pt_print_core::Sequence;
    ///
    /// let numbers = |value| Sequence::parse(value).unwrap().numbers().collect::<Vec<_>>();
    /// assert_eq!(numbers("8:10"), ["8", "9", "10"]);
    /// assert_eq!(numbers("08:10"), ["08", "09", "10"]);
    /// assert_eq!(numbers("5:1:2"), ["5", "3", "1"]);
    /// assert_eq!(Sequence::parse("1:5:0"), None);
    /// ```
    pub fn parse(value: &str) -> Option<Self> {
        let number = |text: &str| -> Option<u64> {
            let digits = (1..=MAX_DIGITS).contains(&text.len())
                && text.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| text.parse().ok()).flatten()
        };
        let mut parts = value.split(':');
        let (from, to) = (parts.next()?, parts.next()?);
        let step = parts.next().map_or(Some(1), number)?;
        if step == 0 || parts.next().is_some() {
            return None;
        }
        let padded = [from, to].into_iter().filter(|text| text.starts_with('0'));
        Some(Self {
            from: number(from)?,
            to: number(to)?,
            step,
            digits: padded.map(str::len).max().unwrap_or(1),
        })
    }

    /// How many numbers there are, at least 1.
    pub fn count(&self) -> u64 {
        self.from.abs_diff(self.to) / self.step + 1
    }

    /// The numbers as printed, in order.
    pub fn numbers(&self) -> impl Iterator<Item = String> + '_ {
        (0..self.count()).map(|index| {
            let distance = index * self.step;
            let number = if self.from <= self.to {
                self.from + distance
            } else {
                self.from - distance
            };
            format!("{number:0digits$}", digits = self.digits)
        })
    }
}

/// `{…}` that is no placeholder of the series.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown placeholder '{{{0}}}', use {{n}}, or {{{{ and }}}} for braces")]
pub struct UnknownPlaceholder(pub String);

/// Replaces the placeholders by the values of one record.
#[derive(Debug)]
pub(crate) struct Filler {
    number: String,
    used: Cell<bool>,
}

impl Filler {
    /// The record of `--sequence` with this number.
    pub fn number(number: String) -> Self {
        Self {
            number,
            used: Cell::new(false),
        }
    }

    /// Whether a placeholder was replaced.
    pub fn used(&self) -> bool {
        self.used.get()
    }

    /// `text` with `{n}` replaced and `{{`, `}}` as braces; formulas (with `latex`), `\u{…}` and
    /// characters behind a backslash (with `markdown`) stay. A brace without a partner is text.
    pub fn fill(
        &self,
        text: &str,
        markdown: bool,
        latex: bool,
    ) -> Result<String, UnknownPlaceholder> {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let length = if let Some((special, length)) = special_part(rest, markdown, latex) {
                match special {
                    Special::Verbatim => out.push_str(&rest[..length]),
                    Special::Code => out.push_str(&self.fill(&rest[..length], false, false)?),
                }
                length
            } else if rest.starts_with("{{") || rest.starts_with("}}") {
                out.push(c);
                2
            } else if let Some(name) = placeholder(rest) {
                if name != NUMBER {
                    return Err(UnknownPlaceholder(name.to_owned()));
                }
                self.used.set(true);
                out.push_str(&self.number);
                name.len() + 2
            } else {
                out.push(c);
                c.len_utf8()
            };
            rest = &rest[length..];
        }
        Ok(out)
    }

    /// `job` with the placeholders of a QR code or an image path replaced; texts are filled line
    /// by line where they are split.
    pub fn fill_job(&self, job: &Job) -> Result<Job, UnknownPlaceholder> {
        Ok(match job {
            Job::QrCode(text) => Job::QrCode(self.fill(text, false, false)?),
            Job::Image { path, scaled } => Job::Image {
                path: match path.to_str() {
                    Some(path) => PathBuf::from(self.fill(path, false, false)?),
                    None => path.clone(),
                },
                scaled: *scaled,
            },
            job => job.clone(),
        })
    }
}

/// The name in the `{name}` at the start of `text`.
fn placeholder(text: &str) -> Option<&str> {
    let (name, _) = text.strip_prefix('{')?.split_once('}')?;
    (!name.contains('{')).then_some(name)
}

/// The records of a series; the sections of [`crate::LabelRequest`] are those of the first
/// record, then those of the second one, and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Records {
    /// The value of each record.
    pub values: Vec<String>,
    /// Sections per record, at least 1.
    pub sections: usize,
}

impl Records {
    /// The record of the section with this index.
    pub(crate) fn place(&self, section: usize) -> Option<RecordPlace> {
        let index = section / self.sections.max(1);
        Some(RecordPlace {
            value: self.values.get(index)?.clone(),
            number: index + 1,
            records: self.values.len(),
            copy: None,
        })
    }
}

/// Where a series stopped, so that the rest can be printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPlace {
    /// The number of `--sequence`.
    pub value: String,
    /// Number of the record, from 1.
    pub number: usize,
    /// How many records there are.
    pub records: usize,
    /// Number of the copy, from 1, and how many there are, if there are several.
    pub copy: Option<(u32, u32)>,
}

impl std::fmt::Display for RecordPlace {
    /// `stopped at {n} = 07 (7 of 24, copy 2 of 3)`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "stopped at {{{NUMBER}}} = {} ({} of {}",
            self.value, self.number, self.records
        )?;
        if let Some((copy, copies)) = self.copy {
            write!(f, ", copy {copy} of {copies}")?;
        }
        f.write_str(")")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn numbers(value: &str) -> Vec<String> {
        Sequence::parse(value).unwrap().numbers().collect()
    }

    fn fill(text: &str, markdown: bool, latex: bool) -> Result<String, UnknownPlaceholder> {
        Filler::number("7".into()).fill(text, markdown, latex)
    }

    #[test]
    fn fr_ext_08_numbers() {
        assert_eq!(numbers("1:3"), ["1", "2", "3"]);
        assert_eq!(numbers("3:1"), ["3", "2", "1"]);
        assert_eq!(numbers("5:5"), ["5"]);
        assert_eq!(numbers("0:20:10"), ["0", "10", "20"]);
        // the end is only reached if it is a multiple of the step
        assert_eq!(numbers("1:10:4"), ["1", "5", "9"]);
        assert_eq!(numbers("10:0:4"), ["10", "6", "2"]);
        assert_eq!(numbers("1:2:9"), ["1"]);
        // leading zeros at either end
        assert_eq!(numbers("098:101"), ["098", "099", "100", "101"]);
        assert_eq!(numbers("9:010"), ["009", "010"]);
        assert_eq!(numbers("00:1"), ["00", "01"]);
        assert_eq!(numbers("8:10:002"), ["8", "10"]);
    }

    #[test]
    fn fr_ext_08_invalid_ranges() {
        for value in [
            "",
            "5",
            ":",
            "1:",
            ":5",
            "1:5:",
            "1:5:0",
            "1:5:1:1",
            "-1:5",
            "1:-5",
            "1:5:-1",
            "+1:5",
            "1..5",
            "1-5",
            "a:f",
            "1.5:3",
            "1: 5",
            "1:1234567890123456789",
        ] {
            assert_eq!(Sequence::parse(value), None, "{value:?}");
        }
    }

    #[test]
    fn fr_ext_08_placeholders() {
        for (text, filled) in [
            ("Port {n}", "Port 7"),
            ("{n}/{n}", "7/7"),
            ("{{n}} {{{n}}}", "{n} {7}"),
            (r#"{"id":{n}}"#, r#"{"id":7}"#),
            // no partner
            ("{n", "{n"),
            ("a}{n}", "a}7"),
            (r"\u{41}{n}", r"\u{41}7"),
            (r"\{n}", r"\7"),
            ("`{n}` $x_{n}$", "`7` $x_7$"),
        ] {
            assert_eq!(fill(text, false, false).as_deref(), Ok(filled), "{text}");
        }
        // a pair of braces is a placeholder, whatever is in it
        assert_eq!(
            fill("{}", false, false),
            Err(UnknownPlaceholder(String::new()))
        );
        assert_eq!(
            fill("{N}", false, false).unwrap_err().to_string(),
            "unknown placeholder '{N}', use {n}, or {{ and }} for braces"
        );
    }

    #[test]
    fn fr_ext_08_formulas_and_markdown() {
        let latex = |text| fill(text, false, true).unwrap();
        assert_eq!(latex(r"$\frac{n}{2}$ {n}"), r"$\frac{n}{2}$ 7");
        assert_eq!(latex(r"\${n}$ {n}"), r"\$7$ 7");
        let markdown = |text| fill(text, true, true).unwrap();
        assert_eq!(markdown("**{n}** `{n}$` $x_{n}$"), "**7** `7$` $x_{n}$");
        assert_eq!(markdown("![](a/{n}.png)"), "![](a/7.png)");
        assert_eq!(markdown(r"\{n\} \\{n}"), r"\{n\} \\7");
    }

    #[test]
    fn fr_ext_08_no_panic() {
        proptest!(|(from in "[0-9]{1,18}", to in "[0-9]{1,18}", step in "[0-9:]{0,18}")| {
            for value in [format!("{from}:{to}"), format!("{from}:{to}:{step}")] {
                if let Some(sequence) = Sequence::parse(&value) {
                    prop_assert!(sequence.count() >= 1);
                    prop_assert!(sequence.numbers().take(3).all(|number| !number.is_empty()));
                }
            }
        });
        proptest!(|(value in "\\PC{0,12}", text in r"[n{}`$\\u1é ]{0,20}", markdown: bool, latex: bool)| {
            let _ = Sequence::parse(&value);
            let _ = fill(&text, markdown, latex);
            // without braces nothing changes
            let plain = text.replace(['{', '}'], "");
            prop_assert_eq!(fill(&plain, markdown, latex), Ok(plain));
        });
    }
}
