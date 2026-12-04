//! Rendering of labels (NFA-12, layer "Render").
//!
//! Turns a list of [`Job`]s into one 1-bit [`Bitmap`]. M1 provides the job model, the bitmap
//! type with PNG input/output, the Markdown rule check and the golden-image helper; text, images,
//! marks and composing follow in milestone M2.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

mod bitmap;
mod job;
pub mod markdown;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use bitmap::{Bitmap, PngError};
pub use job::{Job, MAX_LINES, MAX_TEXT_ENTRIES, PAD_DEFAULT, PAD_MAX};
