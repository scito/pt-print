//! Rendering of labels (NFA-12, layer "Render").
//!
//! Turns a list of [`Job`]s into one 1-bit [`Bitmap`] ([`render_label`]): text (FA-TXT),
//! images (FA-IMG), marks (FA-MRK), composing (FA-OUT-01) and PNG output (FA-OUT-02). Markdown
//! follows in milestone M4.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

mod bitmap;
mod compose;
pub mod font;
pub mod image;
mod job;
pub mod markdown;
pub mod marks;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod text;

pub use bitmap::{Bitmap, PngError};
pub use compose::{LabelStyle, RenderError, RenderEvent, join, render_label};
pub use font::{FontProvider, SystemFonts, is_font_file};
pub use image::{FileImageSource, ImageSource};
pub use job::{Job, MAX_LINES, MAX_TEXT_ENTRIES, PAD_DEFAULT, PAD_MAX};
pub use text::{Align, TextEvent};
