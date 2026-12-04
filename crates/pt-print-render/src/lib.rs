//! Rendering of labels (NFA-12, layer "Render").
//!
//! Turns a list of [`Job`]s into one 1-bit [`Bitmap`] ([`render_label`]): text (FA-TXT),
//! Markdown (FA-MD), images (FA-IMG), marks (FA-MRK), QR codes (FA-QR-01), composing (FA-OUT-01) and PNG output
//! (FA-OUT-02).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

mod bitmap;
mod compose;
pub mod font;
pub mod image;
mod job;
mod length;
pub mod markdown;
pub mod marks;
pub mod qr;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod text;

pub use bitmap::{Bitmap, PngError};
pub use compose::{LabelStyle, RenderError, RenderEvent, join, render_label};
pub use font::{FontProvider, SystemFonts, is_font_file};
pub use image::{FileImageSource, ImageSource};
pub use job::{Job, MAX_LINES, MAX_TEXT_ENTRIES};
pub use length::Length;
pub use qr::{QrEcc, QrError};
pub use text::{Align, TextEvent};
