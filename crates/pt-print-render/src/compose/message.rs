// SPDX-License-Identifier: GPL-3.0-only
//! Events and errors of rendering, with their texts (FR-OUT, FR-IMG-01, FR-CLI-14).

use crate::drawing::DrawError;
use crate::font::FontError;
use crate::frame::FrameTooSmall;
use crate::image::ImageError;
use crate::markdown::MarkdownError;
use crate::math::MathError;
use crate::qr::QrError;
use crate::text::{TextError, TextEvent};

/// What happened while rendering; the CLI turns events into output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderEvent {
    /// The platform font lookup is not available (FR-TXT-03).
    FontLookupUnavailable,
    /// The font file used (FR-TXT-03, `--debug`).
    UsingFontFile(std::path::PathBuf),
    /// No face has the name of the font, the closest one of its family is used (FR-TXT-03, Q-232).
    ClosestFont {
        /// The font as given.
        font: String,
        /// The family.
        family: String,
    },
    /// Font size events of a text block (FR-TXT-04).
    Text(TextEvent),
    /// `-f`: an error that became a warning (FR-CLI-14).
    Forced(RenderError),
}

impl RenderEvent {
    /// Whether it reports the font size of a text block (FR-TXT-04).
    pub(super) fn is_font_size(&self) -> bool {
        matches!(
            self,
            Self::Text(TextEvent::ChoosingFontSize(_) | TextEvent::SettingFontSize(_))
        )
    }

    /// Whether it is about loading a font (FR-TXT-03).
    pub(super) fn is_font(&self) -> bool {
        matches!(
            self,
            Self::FontLookupUnavailable | Self::UsingFontFile(_) | Self::ClosestFont { .. }
        )
    }
}

/// What limits the height of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSpace {
    /// The tape.
    Tape,
    /// The margins of `--vmargin` (FR-OUT-06).
    Margins,
    /// Its row of a stack (`--below`, FR-OUT-11).
    Row,
}

/// An image `-i` higher than the tape, than the space between the `--vmargin` margins or than its
/// row (FR-IMG-01, FR-OUT-06, FR-OUT-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTooHigh {
    /// The image.
    pub path: std::path::PathBuf,
    /// Its height in px.
    pub height: u32,
    /// The tape width in px, or the height of the space for it.
    pub space: u32,
    /// What this space is.
    pub limit: ImageSpace,
}

impl std::fmt::Display for ImageTooHigh {
    /// `image '<file>' is higher than the tape: <h> px, tape <n> px`, or with margins
    /// `… than the space between the --vmargin margins: <h> px, space <n> px`, in a stack
    /// `… than its row: <h> px, row <n> px`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (what, name) = match self.limit {
            ImageSpace::Tape => ("the tape", "tape"),
            ImageSpace::Margins => ("the space between the --vmargin margins", "space"),
            ImageSpace::Row => ("its row", "row"),
        };
        write!(
            f,
            "image '{}' is higher than {what}: {} px, {name} {} px",
            self.path.display(),
            self.height,
            self.space
        )
    }
}

/// A margin of `--vmargin` smaller than the strip at the edge of the tape that is not printed
/// (FR-OUT-06, Q-168).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarginTooSmall {
    /// The margin in px.
    pub margin: u32,
    /// The strip in px.
    pub edge: u32,
    /// Resolution across the tape.
    pub dpi: u32,
    /// Whether `--full-width` helps.
    pub full_width_helps: bool,
}

impl std::fmt::Display for MarginTooSmall {
    /// `--vmargin of <m> px has no effect: <edge> px (<mm> mm) at the edge of the tape are not
    /// printed[, use --full-width]`; the mm are rounded up, so that they are enough as a margin.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tenth_mm = (u64::from(self.edge) * 254).div_ceil(u64::from(self.dpi.max(1)));
        write!(
            f,
            "--vmargin of {} px has no effect: {} px ({}.{} mm) at the edge of the tape are not \
             printed{}",
            self.margin,
            self.edge,
            tenth_mm / 10,
            tenth_mm % 10,
            if self.full_width_helps {
                ", use --full-width"
            } else {
                ""
            }
        )
    }
}

/// Errors when rendering a label.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// Font not found or unknown style (FR-TXT-03).
    #[error(transparent)]
    Font(#[from] FontError),
    /// A text block could not be rendered (FR-TXT-04/05).
    #[error(transparent)]
    Text(#[from] TextError),
    /// An image could not be loaded (FR-IMG-03).
    #[error(transparent)]
    Image(#[from] ImageError),
    /// A Markdown text block could not be rendered (FR-MD-04, FR-MD-05).
    #[error(transparent)]
    Markdown(#[from] MarkdownError),
    /// A formula could not be set (FR-TEX-02, FR-TEX-03).
    #[error(transparent)]
    Math(#[from] MathError),
    /// A QR code could not be rendered (FR-QR-01).
    #[error(transparent)]
    Qr(#[from] QrError),
    /// A drawing from SVG path data could not be rendered (FR-EXT-06).
    #[error(transparent)]
    Draw(#[from] DrawError),
    /// An image `-i` higher than the tape, without `-f` (FR-IMG-01, FR-CLI-14).
    #[error("{0}")]
    ImageTooHigh(ImageTooHigh),
    /// A margin of `--vmargin` without effect, without `-f` (FR-OUT-06, FR-CLI-14).
    #[error("{0}")]
    MarginTooSmall(MarginTooSmall),
    /// `--frame` leaves no space for its content (FR-OUT-09).
    #[error(transparent)]
    Frame(#[from] FrameTooSmall),
    /// `--vmargin` leaves no dot between the margins (FR-OUT-06).
    #[error("--vmargin of {top} px and {bottom} px leaves no dot on a tape of {tape} px")]
    NoRoom {
        /// The white space at the top of the tape in px.
        top: u32,
        /// The white space at the bottom of the tape in px.
        bottom: u32,
        /// The width of the tape in px.
        tape: u32,
    },
    /// The heights and gaps of `--below` leave no dot for a row (FR-OUT-11).
    #[error("--below leaves no dot for row {row} of {rows} on a height of {height} px")]
    NoRow {
        /// The row, from 1 on.
        row: usize,
        /// The number of rows.
        rows: usize,
        /// The height of the stack in px.
        height: u32,
    },
}

impl RenderError {
    /// Whether `-f` cuts off a part of the label instead (FR-CLI-14).
    pub fn is_clipped(&self) -> bool {
        matches!(
            self,
            Self::ImageTooHigh(_)
                | Self::Draw(DrawError::Outside(_))
                | Self::Text(
                    TextError::TooLarge { .. }
                        | TextError::TooLong { .. }
                        | TextError::WordTooLong { .. }
                )
        )
    }
}

/// An error that `-f` tolerates: with `force` the warning, otherwise the error (FR-CLI-14).
///
/// # Errors
/// `error` without `force`.
pub(crate) fn tolerated<E>(error: E, force: bool) -> Result<E, E> {
    if force { Ok(error) } else { Err(error) }
}
