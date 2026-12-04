//! Job model: the print commands of the command line in their order (FA-CLI-03).

use std::path::PathBuf;

use crate::text::Align;

/// Maximum number of text lines in one text block (FA-TXT, V5).
pub const MAX_LINES: usize = 4;

/// Maximum number of entries in one text block: 4 text lines plus 3 Markdown rules (V6, FA-MD-04).
pub const MAX_TEXT_ENTRIES: usize = 2 * MAX_LINES - 1;

/// Largest valid padding in pixels (FA-MRK-02).
pub const PAD_MAX: u32 = 256;

/// Padding used for values outside `1..=PAD_MAX` (FA-MRK-02).
pub const PAD_DEFAULT: u32 = 1;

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
    /// Blank space in pixels (FA-MRK-02).
    Pad(u32),
    /// A QR code of the given content (FA-QR-01).
    QrCode(String),
    /// Alignment of the following text blocks until the next one (`-a`, FA-TXT-05, Q-91); renders
    /// nothing.
    Align(Align),
}

impl Job {
    /// A padding job; values outside `1..=256` become 1 (FA-MRK-02).
    pub fn pad(pixels: i64) -> Self {
        match u32::try_from(pixels) {
            Ok(pixels) if (1..=PAD_MAX).contains(&pixels) => Self::Pad(pixels),
            _ => Self::Pad(PAD_DEFAULT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fa_mrk_02_pad_range() {
        assert_eq!(Job::pad(1), Job::Pad(1));
        assert_eq!(Job::pad(256), Job::Pad(256));
        assert_eq!(Job::pad(0), Job::Pad(1));
        assert_eq!(Job::pad(257), Job::Pad(1));
        assert_eq!(Job::pad(-3), Job::Pad(1));
    }
}
