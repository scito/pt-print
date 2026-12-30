// SPDX-License-Identifier: GPL-3.0-only
//! Series of labels: one label per record, with the values of the record in place of the
//! placeholders `{name}` (FR-EXT-08, FR-EXT-09, Q-223, Q-224).

use std::borrow::Cow;
use std::path::PathBuf;

use pt_print_render::{Job, Special, literal, special_part};

use crate::options::OptionId;
use crate::table::Table;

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
        (0..self.count()).map(|index| self.at(index))
    }

    /// The number at `index`, which is less than [`Sequence::count`].
    fn at(&self, index: u64) -> String {
        let distance = index * self.step;
        let number = if self.from <= self.to {
            self.from + distance
        } else {
            self.from - distance
        };
        format!("{number:0digits$}", digits = self.digits)
    }
}

/// `{…}` that is no placeholder of the series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownPlaceholder {
    /// What stands between the braces.
    pub name: String,
    /// The placeholders there are.
    pub known: Vec<String>,
}

impl std::error::Error for UnknownPlaceholder {}

impl std::fmt::Display for UnknownPlaceholder {
    /// `unknown placeholder '{x}', use {name}, {ip}, or {{ and }} for braces`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown placeholder '{{{}}}', use ", self.name)?;
        for name in &self.known {
            write!(f, "{{{name}}}, ")?;
        }
        f.write_str("or {{ and }} for braces")
    }
}

/// What the labels of a series are made from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Source<'a> {
    /// `--sequence`.
    Sequence(Sequence),
    /// `--data`.
    Table(&'a Table),
}

impl<'a> Source<'a> {
    /// The option.
    pub fn option(self) -> OptionId {
        match self {
            Self::Sequence(_) => OptionId::Sequence,
            Self::Table(_) => OptionId::Data,
        }
    }

    /// How many records there are.
    pub fn count(self) -> u64 {
        match self {
            Self::Sequence(sequence) => sequence.count(),
            Self::Table(table) => u64::try_from(table.rows.len()).unwrap_or(u64::MAX),
        }
    }

    /// The records in order.
    pub fn records(self) -> Box<dyn Iterator<Item = Filler<'a>> + 'a> {
        match self {
            Self::Sequence(sequence) => {
                Box::new((0..sequence.count()).map(move |index| Filler::number(sequence.at(index))))
            }
            Self::Table(table) => Box::new(table.rows.iter().map(|row| {
                let values = table.columns.iter().zip(&row.cells);
                Filler {
                    record: RecordName::Line(row.line),
                    values: values
                        .map(|(name, cell)| (name.as_str(), Cow::Borrowed(cell.as_str())))
                        .collect(),
                }
            })),
        }
    }
}

/// Replaces the placeholders by the values of one record.
#[derive(Debug)]
pub(crate) struct Filler<'a> {
    pub record: RecordName,
    /// The placeholders with their values.
    values: Vec<(&'a str, Cow<'a, str>)>,
}

impl Filler<'_> {
    /// The record of `--sequence` with this number.
    fn number(number: String) -> Self {
        Self {
            values: vec![(NUMBER, Cow::Owned(number.clone()))],
            record: RecordName::Number(number),
        }
    }

    /// A record without values: text can be filled with it only if it has no placeholders.
    pub fn without_values() -> Self {
        Self {
            values: Vec::new(),
            record: RecordName::Line(0),
        }
    }

    /// The first placeholder, for messages.
    pub fn first(&self) -> String {
        let first = self.values.first();
        first.map_or_else(String::new, |(name, _)| (*name).to_owned())
    }

    /// A line of a text with the values as [`literal`], so that nothing in them is read as
    /// Markdown, a formula or `\u`. Formulas (with `latex`), `\u{…}` and characters behind a
    /// backslash (with `markdown`) stay.
    pub fn fill(
        &self,
        text: &str,
        markdown: bool,
        latex: bool,
    ) -> Result<String, UnknownPlaceholder> {
        self.replace(text, markdown, latex, &literal)
    }

    /// `text` with the placeholders replaced and `{{`, `}}` as braces. A brace without a partner is
    /// text.
    fn replace(
        &self,
        text: &str,
        markdown: bool,
        latex: bool,
        shown: &dyn Fn(&str) -> String,
    ) -> Result<String, UnknownPlaceholder> {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let length = if let Some((special, length)) = special_part(rest, markdown, latex) {
                let part = &rest[..length];
                match special {
                    Special::Verbatim => out.push_str(part),
                    Special::Code => out.push_str(&self.replace(part, false, false, shown)?),
                }
                length
            } else if rest.starts_with("{{") || rest.starts_with("}}") {
                out.push(c);
                2
            } else if let Some(name) = placeholder(rest) {
                out.push_str(&shown(self.value(name)?));
                name.len() + 2
            } else {
                out.push(c);
                c.len_utf8()
            };
            rest = &rest[length..];
        }
        Ok(out)
    }

    fn value(&self, name: &str) -> Result<&str, UnknownPlaceholder> {
        let found = self.values.iter().find(|(known, _)| *known == name);
        let (_, value) = found.ok_or_else(|| UnknownPlaceholder {
            name: name.to_owned(),
            known: self
                .values
                .iter()
                .map(|(name, _)| (*name).to_owned())
                .collect(),
        })?;
        Ok(value)
    }

    /// `job` with the placeholders of a QR code or an image path replaced; texts are filled line
    /// by line where they are split.
    pub fn fill_job(&self, job: &Job) -> Result<Job, UnknownPlaceholder> {
        let fill = |text: &str| self.replace(text, false, false, &str::to_owned);
        Ok(match job {
            Job::QrCode(text) => Job::QrCode(fill(text)?),
            Job::Image { path, scaled } => Job::Image {
                path: match path.to_str() {
                    Some(path) => PathBuf::from(fill(path)?),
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

/// Records of a series that the preview shows (FR-EXT-08).
const PREVIEWED: usize = 5;

/// The records of a series; the sections of [`crate::LabelRequest`] are those of the first
/// record, then those of the second one, and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Records {
    /// The records in order.
    pub names: Vec<RecordName>,
    /// Sections per record, at least 1.
    pub sections: usize,
}

impl Records {
    /// The index of the record with this section.
    fn index(&self, section: usize) -> usize {
        section / self.sections.max(1)
    }

    /// How many of the labels with these sections belong to the first [`PREVIEWED`] records that
    /// have a label.
    pub(crate) fn labels_shown(&self, sections: &[usize]) -> usize {
        sections
            .chunk_by(|&a, &b| self.index(a) == self.index(b))
            .take(PREVIEWED)
            .map(<[_]>::len)
            .sum()
    }

    /// The record of the section with this index.
    pub(crate) fn place(&self, section: usize) -> Option<RecordPlace> {
        let index = self.index(section);
        Some(RecordPlace {
            record: self.names.get(index)?.clone(),
            number: index + 1,
            records: self.names.len(),
            copy: None,
        })
    }
}

/// How messages name a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordName {
    /// The number of `--sequence` as printed.
    Number(String),
    /// The line of a row in the file of `--data`.
    Line(usize),
}

impl std::fmt::Display for RecordName {
    /// `{n} = 07` or `line 5`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => write!(f, "{{{NUMBER}}} = {number}"),
            Self::Line(line) => write!(f, "line {line}"),
        }
    }
}

/// Where a series stopped, so that the rest can be printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPlace {
    /// The record.
    pub record: RecordName,
    /// Number of the record, from 1.
    pub number: usize,
    /// How many records there are.
    pub records: usize,
    /// Number of the copy, from 1, and how many there are, if there are several.
    pub copy: Option<(u32, u32)>,
}

impl RecordPlace {
    /// `{n} = 07 (7 of 24, copy 2 of 3)`, `line 5 (4 of 9)`: the record, as `stopped at` and the
    /// line per label of `-v` name it (FR-EXT-08, FR-EXT-19).
    pub fn label(&self) -> String {
        let copy = self.copy.map_or_else(String::new, |(copy, copies)| {
            format!(", copy {copy} of {copies}")
        });
        format!(
            "{} ({} of {}{copy})",
            self.record, self.number, self.records
        )
    }
}

impl std::fmt::Display for RecordPlace {
    /// `stopped at {n} = 07 (7 of 24, copy 2 of 3)`, `stopped at line 5 (4 of 9)`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "stopped at {}", self.label())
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
        let filled = Filler::number("7".into()).fill(text, markdown, latex);
        filled.map(|text| pt_print_render::plain(&text))
    }

    #[test]
    fn fr_ext_08_labels_shown() {
        let shown = |sections: usize, labels: &[usize]| {
            let names = Vec::new();
            Records { names, sections }.labels_shown(labels)
        };
        assert_eq!(shown(1, &[0, 1, 2]), 3);
        assert_eq!(shown(1, &[0, 1, 2, 3, 4, 5, 6]), 5);
        // the second section of every record is empty, or only that of the first one
        assert_eq!(shown(2, &[0, 2, 4, 6, 8, 10, 12]), 5);
        assert_eq!(shown(2, &[0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]), 9);
        // records without a label
        assert_eq!(shown(1, &[1, 3, 5, 7, 9, 11]), 5);
        assert_eq!(shown(2, &[]), 0);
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
            Err(UnknownPlaceholder {
                name: String::new(),
                known: vec!["n".into()],
            })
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
