// SPDX-License-Identifier: GPL-3.0-only
//! Job model: the print commands of the command line in their order (FR-CLI-03).

use std::path::PathBuf;

use crate::Length;
use crate::font_size::FontSize;
use crate::symbol_fonts::SymbolFonts;
use crate::text::Align;
use crate::vertical::VerticalSetting;

/// How `--overlay` draws the next element on top of the previous one (FR-OUT-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlay {
    /// The black dots of both are united.
    #[default]
    Black,
    /// The black dots of the element become white, its ground is transparent.
    White,
}

impl Overlay {
    /// Parses the value of `--overlay` (case-sensitive like `--frame`); `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "black" => Some(Self::Black),
            "white" => Some(Self::White),
            _ => None,
        }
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
    /// Alignment of the following text blocks until the next one (`-a`, FR-TXT-05, Q-91); renders
    /// nothing.
    Align(Align),
    /// `--valign`, `--line-distribution`, `--line-spacing` or `--line-gap` for the following
    /// text blocks until the next one of the same option (FR-TXT-07, M11.2); renders nothing.
    Vertical(VerticalSetting),
    /// `--font`, `--code-font`, `--symbol-fonts` or `--font-size` for the following text blocks until the next one of
    /// the same option (FR-CLI-03, Q-212); renders nothing.
    Font(FontSetting),
}

/// The lines of a text block (FR-TXT-01).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBlock {
    /// The lines; with Markdown or formulas they can contain values of [`crate::literal`].
    pub lines: Vec<String>,
    /// `--font`, `--code-font`, `--symbol-fonts` and `--font-size` between the block and its `-n`, in order: each
    /// applies from the line with this index on (Q-214).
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

/// One of the order-dependent options of the font (FR-CLI-03, Q-212).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontSetting {
    /// `--font` (FR-TXT-03).
    Font(String),
    /// `--code-font` (FR-MD-07).
    CodeFont(String),
    /// `--symbol-fonts` (FR-TXT-03, Q-218).
    SymbolFonts(SymbolFonts),
    /// `--font-size` (FR-TXT-04).
    Size(FontSize),
}

impl FontSetting {
    /// The long name of the option, for messages (V26, V44).
    pub fn option(&self) -> &'static str {
        match self {
            Self::Font(_) => "font",
            Self::CodeFont(_) => "code-font",
            Self::SymbolFonts(_) => "symbol-fonts",
            Self::Size(_) => "font-size",
        }
    }
}

impl Job {
    /// The long name of the option if the job is a setting for the following text blocks
    /// (`-a` and the options of FR-TXT-07), which renders nothing; `None` for print commands.
    pub fn setting_option(&self) -> Option<&'static str> {
        match self {
            Self::Align(_) => Some("align"),
            Self::Vertical(setting) => Some(setting.option()),
            Self::Font(setting) => Some(setting.option()),
            _ => None,
        }
    }

    /// Whether the job has a place among the print commands (not a setting).
    pub fn is_visible(&self) -> bool {
        self.setting_option().is_none()
    }
}

/// The first and the last index of the print commands that `--overlay` draws on top of each other,
/// among them the one at `index` (FR-OUT-10); twice `index` without an overlay. Settings between
/// them do not matter.
pub fn overlay_group(jobs: &[Job], index: usize) -> (usize, usize) {
    let print_commands: Vec<usize> = (0..jobs.len())
        .filter(|&at| jobs.get(at).is_some_and(Job::is_visible))
        .collect();
    let is_overlay = |at: &usize| matches!(jobs.get(*at), Some(Job::Overlay(_)));
    // the elements before or after `index`, from the inside to the outside
    let outermost = |others: &mut dyn Iterator<Item = usize>| {
        let mut found = index;
        while others.next().as_ref().is_some_and(is_overlay) {
            match others.next() {
                Some(at) if !is_overlay(&at) => found = at,
                _ => break,
            }
        }
        found
    };
    let before = print_commands.iter().copied().rev();
    let after = print_commands.iter().copied();
    (
        outermost(&mut before.filter(|&at| at < index)),
        outermost(&mut after.filter(|&at| at > index)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_out_10_overlay_group() {
        let line = || Job::VLine(Length::Px(1));
        let over = || Job::Overlay(Overlay::Black);
        let jobs = [
            line(),
            line(),
            over(),
            Job::Align(Align::Right),
            line(),
            Job::Align(Align::Left),
            over(),
            line(),
            line(),
        ];
        let groups = [0, 1, 4, 7, 8].map(|index| overlay_group(&jobs, index));
        assert_eq!(groups, [(0, 0), (1, 7), (1, 7), (1, 7), (8, 8)]);
        // --overlay without an element before or after it
        assert_eq!(overlay_group(&[over(), line(), over()], 1), (1, 1));
    }

    #[test]
    fn fr_out_10_overlay_values() {
        assert_eq!(Overlay::parse("black"), Some(Overlay::default()));
        assert_eq!(Overlay::parse("white"), Some(Overlay::White));
        assert_eq!(Overlay::parse("White"), None);
    }
}
