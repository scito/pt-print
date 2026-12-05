// SPDX-License-Identifier: GPL-3.0-only
//! Job model: the print commands of the command line in their order (FR-CLI-03).

use std::path::PathBuf;

use crate::Length;
use crate::text::Align;

/// Maximum number of text lines in one text block (FR-TXT, V5).
pub const MAX_LINES: usize = 4;

/// Maximum number of entries in one text block: 4 text lines plus 3 Markdown rules (V6, FR-MD-04).
pub const MAX_TEXT_ENTRIES: usize = 2 * MAX_LINES - 1;

/// One print command; jobs are rendered in order and joined horizontally (FR-OUT-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// A text block with up to [`MAX_TEXT_ENTRIES`] entries (FR-TXT-01).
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
    /// A QR code of the given content (FR-QR-01).
    QrCode(String),
    /// Alignment of the following text blocks until the next one (`-a`, FR-TXT-05, Q-91); renders
    /// nothing.
    Align(Align),
}
