//! Core logic of `pt-print` (NFA-12, layer "Core").
//!
//! The CLI (and later the GUI) collects what the user gave into [`Arguments`], merges it with the
//! configuration file ([`ConfigValues`]) and calls [`resolve`]. `resolve` applies every rule about
//! option combinations and values (FA-CLI-06: V1–V13, V21, V22) and returns a [`LabelRequest`]
//! or a typed [`ValidationError`]. Use cases: [`write_png`] (M2); print, cut and info follow in M3.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

mod arguments;
mod config;
mod jobs;
mod output;
mod request;
mod validate;

pub use arguments::{Arguments, OptionId, TransportKind};
pub use config::ConfigValues;
pub use jobs::JobListBuilder;
pub use output::{FORCED_TAPE_DPI, PngWritten, Ports, UseCaseError, render, write_png};
pub use pt_print_render::{Align, Job, is_font_file};
pub use pt_print_render::{
    FileImageSource, FontProvider, ImageSource, RenderError, RenderEvent, SystemFonts, TextEvent,
};
pub use request::{
    Action, DEFAULT_BT_CHANNEL, DEFAULT_CODE_FONT, DEFAULT_COPIES, DEFAULT_FONT, DEFAULT_LP_DPI,
    DEFAULT_LP_WIDTH_PX, DEFAULT_MODEL, DEFAULT_TIMEOUT_S, LabelRequest, LpTarget, OutputTarget,
    PrinterTarget, Settings, WidthSource,
};
pub use validate::{ValidationError, is_valid_bluetooth_address, resolve};

/// Names of all supported printers for `--list-supported` (FA-INF-02).
pub fn supported_printers() -> impl Iterator<Item = &'static str> {
    pt_print_protocol::device::supported_names()
}
