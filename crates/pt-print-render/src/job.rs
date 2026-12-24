// SPDX-License-Identifier: GPL-3.0-only
//! Job model: the print commands of the command line in their order (FR-CLI-03).

use std::path::PathBuf;

use crate::Length;
use crate::text::Align;
use crate::vertical::VerticalSetting;

/// One print command; jobs are rendered in order and joined horizontally (FR-OUT-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// A text block with any number of lines (FR-TXT-01, M11.1).
    Text(Vec<String>),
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
    /// Alignment of the following text blocks until the next one (`-a`, FR-TXT-05, Q-91); renders
    /// nothing.
    Align(Align),
    /// `--valign`, `--line-distribution`, `--line-spacing` or `--line-gap` for the following
    /// text blocks until the next one of the same option (FR-TXT-07, M11.2); renders nothing.
    Vertical(VerticalSetting),
}

impl Job {
    /// The long name of the option if the job is a setting for the following text blocks
    /// (`-a` and the options of FR-TXT-07), which renders nothing; `None` for print commands.
    pub fn setting_option(&self) -> Option<&'static str> {
        match self {
            Self::Align(_) => Some("align"),
            Self::Vertical(setting) => Some(setting.option()),
            _ => None,
        }
    }

    /// Whether the job renders something (not a setting).
    pub fn is_visible(&self) -> bool {
        self.setting_option().is_none()
    }
}
