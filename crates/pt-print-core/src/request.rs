// SPDX-License-Identifier: GPL-3.0-only
//! The resolved request: what to render and where to send it.

use std::path::PathBuf;

use pt_print_protocol::DeviceInfo;
use pt_print_render::{Align, Job, Length, QrEcc};

/// Default font (FR-TXT-03, Q-45).
pub const DEFAULT_FONT: &str = "Roboto";
/// Default font for inline code (FR-MD-07).
pub const DEFAULT_CODE_FONT: &str = "Roboto Mono";
/// Default number of copies (FR-CLI-02).
pub const DEFAULT_COPIES: i64 = 1;
/// Default status timeout in seconds (FR-CLI-02).
pub const DEFAULT_TIMEOUT_S: i64 = 1;
/// Default RFCOMM channel (FR-CLI-07).
pub const DEFAULT_BT_CHANNEL: u32 = 1;
/// Channels tried by `-N auto`, in this order (FR-BT-03, Q-68).
pub const AUTO_BT_CHANNELS: std::ops::RangeInclusive<u8> = 1..=30;

/// The RFCOMM channel of `-N`/`bt-channel` (FR-BT-01, FR-BT-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtChannel {
    /// A fixed channel (≥ 1).
    Fixed(u32),
    /// `auto`: search channels 1–30 ([`AUTO_BT_CHANNELS`]).
    Auto,
}
/// Default device profile for Bluetooth (FR-BT-02).
pub const DEFAULT_MODEL: &str = "PT-P710BT";
/// Default render dpi for `lp` (FR-LP-01).
pub const DEFAULT_LP_DPI: u32 = 203;
/// Default tape width in pixels for `lp` (FR-LP-01).
pub const DEFAULT_LP_WIDTH_PX: u32 = 203;

/// A complete, valid request (NFR-12: `LabelRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelRequest {
    /// The print commands in order, split at `-C` into sections; each section is a label of its
    /// own (FR-CUT, Q-92). Without `-C` between print commands there is one section.
    pub sections: Vec<Vec<Job>>,
    /// `-C` before the first section: like `--precut` (Q-92).
    pub cut_before: bool,
    /// `-C` after the last section: cut even with `--chain` (Q-92).
    pub cut_after: bool,
    /// Global options.
    pub settings: Settings,
    /// What to do.
    pub action: Action,
}

/// Global options after merging defaults, configuration file and command line (FR-CFG-03).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, missing_docs)]
pub struct Settings {
    pub font: String,
    pub code_font: String,
    /// 0 = automatic (FR-TXT-04).
    pub font_size: i64,
    pub font_margin: i64,
    pub align: Align,
    pub markdown: bool,
    pub middlemark: bool,
    /// `--qr-ecc` (FR-QR-01).
    pub qr_ecc: QrEcc,
    pub chain: bool,
    pub precut: bool,
    pub preview: bool,
    pub debug: bool,
    /// `-q`: no notes and warnings (FR-CLI-12).
    pub quiet: bool,
    pub copies: i64,
    /// Seconds; 0 = wait forever (FR-USB-03).
    pub timeout: i64,
    /// `--margin` (2–127 mm or 14–900 px, Q-94); `None` = printer default (FR-PRN-05).
    pub margin: Option<Length>,
}

/// A printer reached directly (USB or Bluetooth).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrinterTarget {
    /// First supported USB printer (FR-USB-01).
    Usb,
    /// Bluetooth RFCOMM (FR-BT-01).
    Bluetooth {
        /// MAC address `XX:XX:XX:XX:XX:XX`.
        address: String,
        /// RFCOMM channel, or `auto` (FR-BT-03).
        channel: BtChannel,
        /// Device profile (FR-BT-02).
        model: &'static DeviceInfo,
    },
    /// Bluetooth via a serial port of the OS (Windows, macOS; FR-PLT-02).
    BluetoothPort {
        /// Port name, e.g. `COM5` or `/dev/cu.PT-P710BT…`.
        port: String,
        /// Device profile (FR-BT-02).
        model: &'static DeviceInfo,
    },
}

/// Output via `lp` (FR-LP-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LpTarget {
    /// Render dpi.
    pub dpi: u32,
    /// Tape width in pixels.
    pub width_px: u32,
    /// Additional `lp` arguments, split like a shell argument list (FR-LP-02).
    pub options: Vec<String>,
}

/// Where a print goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputTarget {
    /// A printer via USB or Bluetooth.
    Printer(PrinterTarget),
    /// CUPS via `lp`.
    Lp(LpTarget),
}

/// Where the tape width for PNG output comes from (FR-OUT-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidthSource {
    /// `--force-tape-width`.
    Forced(u32),
    /// Status of the printer (nothing is printed).
    Printer(PrinterTarget),
    /// `--lp-width-px` and `--lp-dpi`.
    Lp(LpTarget),
}

/// What the request does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Cut immediately (FR-CUT).
    Cut(PrinterTarget),
    /// Show printer and tape information (FR-INF-01).
    Info(PrinterTarget),
    /// Write a PNG instead of printing (FR-OUT-02).
    WritePng {
        /// Output file.
        path: PathBuf,
        /// Source of the tape width.
        width: WidthSource,
    },
    /// Print (FR-OUT-03, FR-LP-01).
    Print(OutputTarget),
}
