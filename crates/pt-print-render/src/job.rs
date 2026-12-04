//! Job model: the print commands of the command line in their order (FA-CLI-03).

use std::path::PathBuf;

use crate::Length;
use crate::text::Align;

/// Maximum number of text lines in one text block (FA-TXT, V5).
pub const MAX_LINES: usize = 4;

/// Maximum number of entries in one text block: 4 text lines plus 3 Markdown rules (V6, FA-MD-04).
pub const MAX_TEXT_ENTRIES: usize = 2 * MAX_LINES - 1;

/// One print command; jobs are rendered in order and joined horizontally (FA-OUT-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// A text block with up to [`MAX_TEXT_ENTRIES`] entries (FA-TXT-01).
    Text(Vec<String>),
    /// A PNG image; `scaled` shrinks it to the tape width (FA-IMG-01, FA-IMG-02).
    Image {
        /// Path of the image, `-` for stdin (FA-IMG-03).
        path: PathBuf,
        /// Whether the image is scaled down if higher than the tape (`-I`).
        scaled: bool,
    },
    /// A dashed cut mark (FA-MRK-01).
    Cutmark,
    /// Blank space (FA-MRK-02); at least 1 pixel.
    Pad(Length),
    /// A QR code of the given content (FA-QR-01).
    QrCode(String),
    /// Alignment of the following text blocks until the next one (`-a`, FA-TXT-05, Q-91); renders
    /// nothing.
    Align(Align),
}
