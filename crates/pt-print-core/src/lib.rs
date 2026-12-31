// SPDX-License-Identifier: GPL-3.0-only
//! Core logic of `pt-print` (NFR-12, layer "Core").
//!
//! The CLI (and later the GUI) collects what the user gave into [`Arguments`], merges it with the
//! configuration file ([`ConfigValues`]) and calls [`resolve`]. `resolve` applies every rule about
//! option combinations and values (FR-CLI-06) and returns a [`LabelRequest`] or a typed
//! [`ValidationError`]. Use cases: [`execute`] runs any request (print, `--cut`, `--info`, PNG
//! output, preview, `lp`), [`write_png`] the PNG output without a printer.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

mod arguments;
mod block_rules;
mod config;
mod entry;
mod font_query;
mod global;
mod jobs;
mod joints;
mod lists;
mod lp;
mod options;
mod output;
mod platform;
mod preview;
mod printer;
mod records;
mod request;
mod settings;
mod show_config;
mod table;
mod text_file;
mod validate;

pub use arguments::{Arguments, TransportKind, tape_of_width, tape_widths, tape_widths_text};
pub use config::{ConfigError, ConfigValues, parse_config};
pub use entry::Entry;
pub use font_query::{FontQuery, FoundFonts};
pub use global::{Auto, GlobalOptions, Switch, Switches};
pub use jobs::JobListBuilder;
pub use lists::{
    FONT_SAMPLE, SymbolList, check_symbol_picture, font_sample, list_symbols, symbol_picture,
};
pub use lp::{NoSpooler, SpoolError, Spooler};
pub use options::{OptionId, Scope};
pub use output::{FORCED_TAPE_DPI, PngWritten, Ports, UseCaseError, write_png};
pub use platform::Platform;
pub use preview::{
    LabelLengths, LongLabel, MinimumLength, NoPreview, Preview, PreviewError, Strips,
};
pub use printer::{
    ConnectedPrinter, Devices, DoneLabel, Event, InfoReport, Outcome, PrinterError, PrinterModel,
    Reporter, execute, list_connected, list_paired, list_paired_within, paired_states,
    raster_image, supported_models,
};
pub use pt_print_protocol::session::{PrintError, StatusReadError};
pub use pt_print_protocol::status::{
    Status, StopReason, error_names, media_type_name, raw_dump, tape_color, text_color,
};
pub use pt_print_protocol::{
    BluetoothConnector, Clock, DeviceDiscovery, PairedDevice, PairedState, SerialPortInfo,
    SerialPortKind, SystemClock, TapeInfo, TransportError, UsbDiscovery, UsbPortDetails,
    bluetooth_connector,
};
pub use pt_print_render::{
    Align, Angle, Bitmap, DEFAULT_TEXT_THRESHOLD, DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION,
    Direction, Dither, Ends, FontSetting, FontSettings, FontSize, FrameStyle, Job, JobSettings,
    Length, Ligatures, LineDistribution, LineSpacing, MAX_IMAGE_THRESHOLD, MAX_TEXT_THRESHOLD,
    Overlay, OverviewError, QrEcc, RowHeight, Setting, Symbol, SymbolFonts, SymbolGroup, VAlign,
    VBox, ViewBox, cable_diameter_in_range, column_gap_in_range, draw_stroke_in_range,
    escape_unicode, is_font_file, line_gap_in_range, max_len_in_range, measure_extra_valid,
    mm_and_px, px_to_mm, widths_name,
};
pub use pt_print_render::{
    EmbeddedFont, FileImageSource, FontDetails, FontFamily, FontGroup, FontProvider, ImageSource,
    RenderError, RenderEvent, SystemFonts, TextError, TextEvent, UNICODE_VERSION, embedded_fonts,
};
pub use records::{RecordName, RecordPlace, Records, Sequence, UnknownPlaceholder};
pub use request::{
    AUTO_BT_ADDRESS, AUTO_BT_CHANNELS, Action, BtAddress, BtChannel, DEFAULT_BT_CHANNEL,
    DEFAULT_CODE_FONT, DEFAULT_COPIES, DEFAULT_FONT, DEFAULT_LP_DPI, DEFAULT_LP_WIDTH_PX,
    DEFAULT_MODEL, DEFAULT_TIMEOUT_S, KnownWidth, LabelRequest, LpTarget, MAX_CUT_EVERY,
    MAX_FORCED_WIDTH_PX, MAX_LP_DPI, MAX_LP_WIDTH_PX, OutputTarget, PrinterTarget, Settings,
    WidthSource,
};
pub use settings::{AUTO, NONE, font_size, setting};
pub use show_config::{GivenValue, show_config};
pub use table::{DataError, DataFile, Row, Table};
pub use text_file::{PrepareError, Prepared, TextFile, TextFileError, TextFileKind, prepare};
pub use validate::{
    ValidationError, check_quiet_and_verbose, debug_and_quiet, is_valid_bluetooth_address, resolve,
};

/// Names of all supported printers for `--list-supported` (FR-INF-02).
pub fn supported_printers() -> impl Iterator<Item = &'static str> {
    pt_print_protocol::device::listed().map(|device| device.name)
}

/// The USB devices of the system, to look for printers in (FR-USB-01).
pub fn usb_discovery() -> UsbDiscovery {
    UsbDiscovery::new(pt_print_protocol::device::BROTHER_VENDOR_ID)
}
