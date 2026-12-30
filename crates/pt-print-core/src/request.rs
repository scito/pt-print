// SPDX-License-Identifier: GPL-3.0-only
//! The resolved request: what to render and where to send it.

use std::path::PathBuf;

use pt_print_protocol::{DeviceInfo, TapeInfo};
use pt_print_render::{Ends, Job, JobSettings, QrEcc};

use crate::records::Records;

/// Default font: the embedded Roboto (FR-TXT-03, Q-45, Q-222).
pub const DEFAULT_FONT: &str = pt_print_render::AUTO_FONT;
/// Default font for inline code: the embedded Roboto Mono (FR-MD-07, Q-222).
pub const DEFAULT_CODE_FONT: &str = pt_print_render::AUTO_FONT;
/// Default number of copies (FR-CLI-02).
pub const DEFAULT_COPIES: u32 = 1;

/// Default of `--cut-every`: a cut after every label (FR-OUT-05).
pub const DEFAULT_CUT_EVERY: u32 = 1;
/// Largest `--cut-every` (FR-OUT-05, as C).
pub const MAX_CUT_EVERY: u32 = 99;

/// Largest `--force-tape-width` in px (FR-CLI-02, Q-249).
pub const MAX_FORCED_WIDTH_PX: u32 = 1000;
/// Largest `--lp-dpi` (FR-LP-01, Q-249).
pub const MAX_LP_DPI: u32 = 2400;
/// Largest `--lp-width-px` (FR-LP-01, Q-249).
pub const MAX_LP_WIDTH_PX: u32 = 2400;
/// Default status timeout in seconds (FR-CLI-02); a device may need more (Q-110).
pub const DEFAULT_TIMEOUT_S: u32 = 1;
/// Default RFCOMM channel (FR-CLI-07, Q-63): the search of `-N auto`.
pub const DEFAULT_BT_CHANNEL: BtChannel = BtChannel::Auto;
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

/// The printer of `-B`/`bt-address` (FR-BT-01, FR-EXT-16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtAddress {
    /// A MAC address `XX:XX:XX:XX:XX:XX`.
    Fixed(String),
    /// `auto`: the only paired printer.
    Auto,
}

/// The value of `-B` and `bt-address` for [`BtAddress::Auto`].
pub const AUTO_BT_ADDRESS: &str = "auto";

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
    /// The records whose labels the sections are (FR-EXT-08).
    pub records: Option<Records>,
    /// `-C` before the first section: like `--auto-cut` (Q-92).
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
    /// `--text-threshold` in percent; `None`: the default of the resolution (FR-TXT-06).
    pub text_threshold: Option<u8>,
    /// The order-dependent settings before the first of their options (FR-CLI-03).
    pub job: JobSettings,
    /// `--measure-extra`: added to the measuring text with `--vbox measure` (Q-141).
    pub measure_extra: String,
    pub markdown: bool,
    /// `--latex`: formulas `$…$` in texts (FR-TEX).
    pub latex: bool,
    pub middlemark: bool,
    /// `--qr-ecc` (FR-QR-01).
    pub qr_ecc: QrEcc,
    pub chain: bool,
    pub precut: bool,
    /// `--mirror` (FR-OUT-04).
    pub mirror: bool,
    /// `--cut-every`: cut after every n copies, 0 = never between copies (FR-OUT-05).
    pub cut_every: u32,
    /// `--high-resolution` (FR-PRN-07); the printer decides whether it applies.
    pub high_resolution: bool,
    /// `--compress` (FR-PRN-08); only reference models compress.
    pub compress: bool,
    /// `--halfcut` (FR-PRN-09); only models with a half cutter.
    pub halfcut: bool,
    /// `--full-width`: up to the edges of the tape (FR-OUT-08); not with `lp`.
    pub full_width: bool,
    /// `--compensate-cut` (FR-PRN-10); only models that lose a raster line at the cut.
    pub compensate_cut: bool,
    /// `--usb-serial`: the USB printer with this serial number (FR-EXT-02); `None` with another
    /// transport.
    pub usb_serial: Option<String>,
    pub preview: bool,
    pub debug: bool,
    /// `-q`: no notes and warnings (FR-CLI-12).
    pub quiet: bool,
    /// `-v`: a line for every printed label of a series or of copies (FR-EXT-19).
    pub verbose: bool,
    /// `-f`: an image or text that does not fit is clipped with a warning (FR-CLI-14).
    pub force: bool,
    /// At least 1.
    pub copies: u32,
    /// Seconds; 0 = wait forever (FR-USB-03); `None` = not given, see [`Settings::status_timeout`].
    pub timeout: Option<u32>,
    /// `--margin` (2–127 mm or 14–900 px, Q-94); `None` = printer default (FR-PRN-05).
    pub margin: Option<Ends>,
    /// `--require-tape`: the tape that must be in the printer (FR-EXT-10).
    pub require_tape: Option<&'static TapeInfo>,
}

impl Settings {
    /// Status timeout in seconds for `device`: `--timeout` or the configuration key `timeout`
    /// if given, otherwise the minimum of the device, otherwise [`DEFAULT_TIMEOUT_S`]
    /// (FR-USB-03, Q-110).
    pub fn status_timeout(&self, device: &DeviceInfo) -> u32 {
        self.timeout
            .or(device.min_timeout_s)
            .unwrap_or(DEFAULT_TIMEOUT_S)
    }
}

/// A printer reached directly (USB or Bluetooth).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrinterTarget {
    /// First supported USB printer (FR-USB-01).
    Usb,
    /// Bluetooth RFCOMM (FR-BT-01).
    Bluetooth {
        /// MAC address, or `auto` (FR-EXT-16).
        address: BtAddress,
        /// RFCOMM channel, or `auto` (FR-BT-03).
        channel: BtChannel,
        /// Device profile (FR-BT-02); `None` with [`BtAddress::Auto`] without a model given: that
        /// of the device name.
        model: Option<&'static DeviceInfo>,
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

/// A tape width that is known without a printer (FR-OUT-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnownWidth {
    /// `--force-tape-width`.
    Forced(u32),
    /// `--tape-width`: as if this tape were inserted in this model (Q-190).
    Tape {
        /// The tape.
        tape: &'static TapeInfo,
        /// `--model` or the PT-P710BT.
        model: &'static DeviceInfo,
    },
    /// `--lp-width-px` and `--lp-dpi`.
    Lp(LpTarget),
}

/// Where the tape width for PNG output comes from (FR-OUT-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidthSource {
    /// The command line or the configuration file.
    Known(KnownWidth),
    /// Status of the printer (nothing is printed).
    Printer(PrinterTarget),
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
    /// Only show the label, without a printer (FR-PRV-01, Q-190).
    Preview(KnownWidth),
    /// Print (FR-OUT-03, FR-LP-01).
    Print(OutputTarget),
}

impl Action {
    /// Whether labels are rendered; `--info` and `-C` alone have none.
    pub fn renders(&self) -> bool {
        !matches!(self, Self::Info(_) | Self::Cut(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(timeout: Option<u32>) -> Settings {
        Settings {
            text_threshold: None,
            job: JobSettings::default(),
            measure_extra: String::new(),
            markdown: false,
            latex: false,
            middlemark: false,
            qr_ecc: QrEcc::default(),
            chain: false,
            precut: false,
            mirror: false,
            cut_every: 1,
            high_resolution: false,
            compress: false,
            halfcut: false,
            full_width: false,
            compensate_cut: false,
            usb_serial: None,
            preview: false,
            debug: false,
            quiet: false,
            verbose: false,
            force: false,
            copies: 1,
            timeout,
            margin: None,
            require_tape: None,
        }
    }

    #[test]
    fn q_110_status_timeout() {
        let device = |name| pt_print_protocol::device::find_by_name(name).unwrap();
        let e560bt = device("PT-E560BT");
        let p710bt = device("PT-P710BT");
        assert_eq!(settings(None).status_timeout(e560bt), 10);
        assert_eq!(settings(None).status_timeout(p710bt), 1);
        assert_eq!(settings(Some(2)).status_timeout(e560bt), 2);
        assert_eq!(settings(Some(0)).status_timeout(e560bt), 0);
    }
}
