// SPDX-License-Identifier: GPL-3.0-only
//! The errors with a printer (FR-USB-01…03, FR-STS-01/02).

use pt_print_protocol::session::{PrintError, StatusReadError};
use pt_print_protocol::{PairedDevice, TransportError, tape};

use crate::preview::LongLabel;

/// Errors with a printer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrinterError {
    /// FR-USB-01, exit 5.
    #[error("No P-Touch printer found on USB (remember to put switch to position E)")]
    NotFound,
    /// `--usb-serial` matched no printer (FR-EXT-02), exit 5.
    #[error("No P-Touch printer with serial {0} found")]
    SerialNotFound(String),
    /// FR-USB-01, exit 5.
    #[error(
        "Printer is in P-Lite Mode, which is unsupported\n\nTurn off P-Lite mode by changing switch from position EL to position E\nor by pressing the PLite button for ~ 2 seconds (or consult the manual)"
    )]
    PLite,
    /// FR-USB-01, exit 5.
    #[error(
        "Unfortunately, that printer currently is unsupported (it has a different raster data transfer)"
    )]
    UnsupportedRaster,
    /// Enumerating USB devices failed, exit 5.
    #[error("cannot list USB devices: {0}")]
    Enumerate(TransportError),
    /// `--list-bluetooth`: no paired printer (FR-EXT-14), exit 5.
    #[error("No paired P-Touch printer found")]
    NoPairedPrinter,
    /// `-B auto` with several paired printers (FR-EXT-16), exit 5; the CLI lists them.
    #[error("several paired P-Touch printers found, choose one with -B <MAC>")]
    SeveralPairedPrinters(Vec<PairedDevice>),
    /// The paired devices cannot be listed (FR-EXT-14), exit 5.
    #[error("cannot list Bluetooth devices: {0}")]
    ListPaired(TransportError),
    /// Opening or claiming the device failed, exit 5 (Q-57).
    #[error("cannot open {name}: {error}")]
    Open {
        /// Model name.
        name: &'static str,
        /// Reason.
        error: TransportError,
    },
    /// FR-BT-01, exit 5.
    #[error("could not connect to bluetooth device {address} on channel {channel}: {error}")]
    Connect {
        /// MAC address.
        address: String,
        /// RFCOMM channel.
        channel: u32,
        /// Reason.
        error: TransportError,
    },
    /// FR-PLT-02, exit 5.
    #[error("could not open bluetooth port {port}: {error}")]
    OpenPort {
        /// Serial port.
        port: String,
        /// Reason.
        error: TransportError,
    },
    /// FR-USB-03, exit 1 (the CLI adds `ptouch_getstatus() failed`).
    #[error(transparent)]
    Status(StatusReadError),
    /// No status reply over Bluetooth (FR-BT-01), exit 1; the CLI adds `ptouch_getstatus()
    /// failed` and a hint on the channel.
    #[error("{error}")]
    BluetoothNoStatus {
        /// The timeout.
        error: StatusReadError,
        /// RFCOMM channel used.
        channel: u32,
    },
    /// `-N auto`: no channel of 1–30 answered (FR-BT-03, Q-82), exit 1.
    #[error(
        "no status reply on any bluetooth channel (1-30): the printer may be busy or another \
         program is connected to it"
    )]
    NoChannel,
    /// No status reply over a Bluetooth serial port (FR-PLT-02), exit 1; the CLI adds
    /// `ptouch_getstatus() failed` and a hint.
    #[error("{error}")]
    BluetoothPortNoStatus {
        /// The timeout.
        error: StatusReadError,
        /// Serial port used.
        port: String,
    },
    /// Status type `02` or error bits before printing (FR-STS-01, Ref. 1 (3)), exit 1.
    #[error("{0}")]
    NotReady(String),
    /// `--require-tape`: another tape is in the printer (FR-EXT-10), exit 1; nothing was printed.
    #[error("wrong tape: {}", wrong_tape(*.inserted_mm, *.heat_shrink, .required))]
    WrongTape {
        /// Media width of the status.
        inserted_mm: u8,
        /// Heat shrink tube instead of tape.
        heat_shrink: bool,
        /// Width of `--require-tape` in mm.
        required: &'static str,
    },
    /// Status type `04` (FR-STS-01), exit 2.
    #[error("printer turned off")]
    TurnedOff,
    /// Unknown status type (FR-STS-01), exit 2.
    #[error("invalid status type 0x{0:02x}")]
    InvalidStatusType(u8),
    /// The label is higher than the tape (FR-PRN-02 step 1, E5), exit 1.
    #[error("{0}")]
    TooLarge(PrintError),
    /// The label is longer than the printer prints (FR-PRN-06), exit 1; nothing was sent.
    #[error("{0}")]
    TooLong(LongLabel),
    /// Sending or printing failed (FR-OUT-03, FR-STS-02), exit 2.
    #[error("{0}")]
    Print(PrintError),
    /// `--cut` failed (FR-CUT), exit 2; the CLI adds `cut failed`.
    #[error("{0}")]
    Cut(PrintError),
}

fn wrong_tape(inserted_mm: u8, heat_shrink: bool, required: &str) -> String {
    if heat_shrink {
        return format!("heat shrink tube in the printer, {required} mm tape required");
    }
    let inserted = tape::find_by_mm(inserted_mm).map_or_else(
        || inserted_mm.to_string(),
        |tape| tape.width_mm().to_owned(),
    );
    format!("{inserted} mm in the printer, {required} mm required")
}
