// SPDX-License-Identifier: GPL-3.0-only
//! Job model: the print commands of the command line in their order (FR-CLI-03).

use std::path::PathBuf;

use crate::Length;
use crate::decimal::digits;
use crate::settings::{FontSetting, Setting};
use crate::words::named;

/// How `--overlay` draws the next element on top of the previous one (FR-OUT-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlay {
    /// The black dots of both are united.
    #[default]
    Black,
    /// The black dots of the element become white, its ground is transparent.
    White,
}

named!(Overlay {
    "black" => Black,
    "white" => White,
});

/// The height of a row of `--below` (FR-OUT-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowHeight {
    /// A length across the tape.
    Length(Length),
    /// Percent of the height of the stack without the gaps, 1–99.
    Percent(u8),
}

impl RowHeight {
    /// Parses a length of 0.1–100 mm or 1–1417 px or a percentage of `1%`–`99%`.
    ///
    /// ```
    /// use pt_print_render::{Length, RowHeight};
    ///
    /// assert_eq!(RowHeight::parse("4"), Some(RowHeight::Length(Length::mm(4))));
    /// assert_eq!(RowHeight::parse("30%"), Some(RowHeight::Percent(30)));
    /// assert_eq!(RowHeight::parse("100%"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(number) = text.strip_suffix('%') {
            let percent = digits(number)?.parse().ok();
            return percent
                .filter(|percent| (1..=99).contains(percent))
                .map(Self::Percent);
        }
        Length::parse(text)
            .filter(|length| length.within(&(10..=10_000), &(1..=1417)))
            .map(Self::Length)
    }
}

/// One print command; jobs are rendered in order and joined horizontally (FR-OUT-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// A text block with any number of lines (FR-TXT-01, M11.1).
    Text(TextBlock),
    /// A PNG image; `scaled` shrinks it to the tape width (FR-IMG-01, FR-IMG-02).
    Image {
        /// Path of the image, `-` for stdin (FR-IMG-03).
        path: PathBuf,
        /// Whether the image is scaled down if higher than the tape (`-I`).
        scaled: bool,
    },
    /// A dashed cut mark (FR-MRK-01).
    Cutmark,
    /// Blank space (FR-MRK-02); at least 1 pixel.
    Pad(Length),
    /// A black vertical line of this length along the tape (`--vline`, FR-MRK-04).
    VLine(Length),
    /// A QR code of the given content (FR-QR-01).
    QrCode(String),
    /// A drawing from SVG path data (`--draw-svg-path`, FR-EXT-06).
    SvgPath(String),
    /// The next print command is drawn on top of the previous one (`--overlay`, FR-OUT-10); keeps
    /// its place among the print commands, renders nothing itself.
    Overlay(Overlay),
    /// The next print command is a row below the previous one (`--below`, FR-OUT-11), as high as
    /// given or with an equal share of the rest; like [`Job::Overlay`] it renders nothing itself.
    Below(Option<RowHeight>),
    /// An order-dependent setting for the following print commands until the next one of the same
    /// option (FR-CLI-03); renders nothing.
    Setting(Setting),
}

/// The lines of a text block (FR-TXT-01).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBlock {
    /// The lines; with Markdown or formulas they can contain values of [`crate::literal`].
    pub lines: Vec<String>,
    /// `--font`, `--code-font`, `--symbol-fonts` and `--font-size` between the block and its `-n`,
    /// in order: each applies from the line with this index on (Q-214).
    pub fonts: Vec<(usize, FontSetting)>,
}

impl From<Vec<String>> for TextBlock {
    fn from(lines: Vec<String>) -> Self {
        Self {
            lines,
            fonts: Vec::new(),
        }
    }
}

impl FromIterator<String> for TextBlock {
    fn from_iter<I: IntoIterator<Item = String>>(lines: I) -> Self {
        lines.into_iter().collect::<Vec<_>>().into()
    }
}

impl Job {
    /// The setting, if the job is one.
    pub fn setting(&self) -> Option<&Setting> {
        match self {
            Self::Setting(setting) => Some(setting),
            _ => None,
        }
    }

    /// The text block, if the job is one.
    pub(crate) fn text(&self) -> Option<&TextBlock> {
        match self {
            Self::Text(block) => Some(block),
            _ => None,
        }
    }

    /// Whether it joins the print commands before and after it to one element (`--overlay`,
    /// `--below`).
    pub fn is_joint(&self) -> bool {
        matches!(self, Self::Overlay(_) | Self::Below(_))
    }

    /// Whether the job has a place among the print commands (not a setting).
    pub fn is_visible(&self) -> bool {
        self.setting().is_none()
    }
}

/// The `--overlay` or `--below` that joins the print command at `index` with the one before or
/// after it (FR-OUT-10, FR-OUT-11). Settings between them do not matter.
pub fn joint(jobs: &[Job], index: usize) -> Option<&Job> {
    fn next<'a>(others: impl Iterator<Item = &'a Job>) -> Option<&'a Job> {
        let mut others = others.filter(|job| job.is_visible());
        let joint = others.next().filter(|job| job.is_joint())?;
        others.next().filter(|job| !job.is_joint()).map(|_| joint)
    }
    next(jobs.iter().take(index).rev()).or_else(|| next(jobs.iter().skip(index + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Align;

    #[test]
    fn fr_out_10_overlaid_print_commands() {
        let line = || Job::VLine(Length::Px(1));
        let over = || Job::Overlay(Overlay::Black);
        let jobs = [
            line(),
            line(),
            over(),
            Job::Setting(Setting::Align(Align::Right)),
            line(),
            Job::Setting(Setting::Align(Align::Left)),
            over(),
            line(),
            line(),
        ];
        let overlaid = [0, 1, 4, 7, 8].map(|index| joint(&jobs, index).is_some());
        assert_eq!(overlaid, [false, true, true, true, false]);
        // --overlay without an element before or after it
        assert!(joint(&[over(), line(), over()], 1).is_none());
    }

    #[test]
    fn fr_out_11_row_heights() {
        for (text, height) in [
            ("0.1", RowHeight::Length(Length::CentiMm(10))),
            ("100mm", RowHeight::Length(Length::mm(100))),
            ("1417px", RowHeight::Length(Length::Px(1417))),
            ("1%", RowHeight::Percent(1)),
            ("99%", RowHeight::Percent(99)),
        ] {
            assert_eq!(RowHeight::parse(text), Some(height), "{text}");
        }
        for text in [
            "", "0", "0.09", "100.01", "0px", "1418px", "0%", "100%", "%", "2.5%", "-3%", "4 %",
            "300%", "auto",
        ] {
            assert_eq!(RowHeight::parse(text), None, "{text}");
        }
    }

    #[test]
    fn fr_out_10_overlay_values() {
        assert_eq!(Overlay::parse("black"), Some(Overlay::default()));
        assert_eq!(Overlay::parse("white"), Some(Overlay::White));
        assert_eq!(Overlay::parse("White"), None);
    }
}
