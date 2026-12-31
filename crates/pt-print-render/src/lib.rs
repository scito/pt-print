// SPDX-License-Identifier: GPL-3.0-only
//! Rendering of labels (NFR-12, layer "Render").
//!
//! Turns a list of [`Job`]s into one 1-bit [`Bitmap`] ([`render_label`]): text (FR-TXT),
//! Markdown (FR-MD), LaTeX formulas (FR-TEX), images (FR-IMG), marks (FR-MRK), QR codes (FR-QR-01),
//! drawings from SVG path data (FR-EXT-06), composing (FR-OUT-01) and PNG output
//! (FR-OUT-02).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

mod bidi;
#[cfg(test)]
mod bidi_tests;
mod bitmap;
mod block;
mod compose;
mod contents;
mod decimal;
mod drawing;
mod embedded;
mod escape;
mod flag;
pub mod font;
mod font_details;
mod font_size;
mod frame;
pub mod image;
mod job;
mod layout_option;
mod length;
mod line;
mod literal;
pub mod markdown;
pub mod marks;
pub mod math;
mod max_len;
mod numeric;
mod overview;
mod preview;
pub mod qr;
mod resolution;
mod rotate;
mod settings;
mod size_search;
mod symbol_fonts;
mod symbols;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod text;
mod upright;
mod vertical;
mod words;
mod wrap;

pub use bidi::Direction;
pub use bitmap::{Bitmap, PngError};
pub use compose::{
    ImageSpace, ImageTooHigh, Label, LabelStyle, MarginTooSmall, Margins, RenderError, RenderEvent,
    join, render_label, render_with_margins,
};
pub use contents::{Contents, Cut, Side, Size};
pub use drawing::{DrawError, ViewBox, draw_stroke_in_range};
pub use embedded::{EmbeddedFont, UNICODE_VERSION, embedded_fonts};
pub use escape::{InvalidCharacter, Special, escape_unicode, special_part, unescape_unicode};
pub use font::{
    AUTO_FONT, FontData, FontError, FontFamily, FontProvider, FontSpec, SystemFonts, find_fonts,
    font_properties, is_font_file, widths_name,
};
pub use font_details::{Coverage, FontDetails, FontGroup, character_properties};
pub use font_size::FontSize;
pub use frame::{FrameStyle, FrameTooSmall};
pub use image::{
    DEFAULT_IMAGE_THRESHOLD, Dither, FileImageSource, ImageSource, MAX_IMAGE_THRESHOLD,
};
pub use job::{Job, Overlay, RowHeight, TextBlock, joint};
pub use layout_option::LayoutOption;
pub use length::{Ends, Length, MM_PER_INCH, mm_and_px, px_per_mm, px_to_mm, short_mm};
pub use literal::{literal, plain};
pub use max_len::max_len_in_range;
pub use overview::{
    OverviewError, font_overview, symbol_grid, symbol_group_overview, symbol_overview,
};
pub use preview::{LostLine, Note, Piece, TapePreview};
pub use qr::{QrEcc, QrError};
pub use resolution::Resolution;
pub use settings::{DEFAULT_ROW_GAP, FontSetting, FontSettings, JobSettings, Setting};
pub use symbol_fonts::SymbolFonts;
pub use symbols::{Symbol, SymbolGroup, find_symbols, symbol_groups};
pub use text::{
    Align, DEFAULT_TEXT_THRESHOLD, DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION, Excess, LengthLimit,
    Ligatures, MAX_TEXT_THRESHOLD, MIN_FONT_SIZE, TextError, TextEvent,
};
pub use vertical::{
    Angle, LineDistribution, LineSpacing, VAlign, VBox, cable_diameter_in_range,
    column_gap_in_range, line_gap_in_range, measure_extra_valid, row_gap_in_range,
};
