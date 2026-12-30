// SPDX-License-Identifier: GPL-3.0-only
//! Brother P-Touch raster protocol (NFR-12, layer "Protocol"; NFR-13).
//!
//! Device table (spec appendix A), tape table (appendix B), the status reply and its evaluation
//! (appendix C, Ref. 4 "ESC i S", FR-STS-01), typed commands with an annotating decoder, PackBits,
//! raster lines and the print session with its two profiles (reference, device flags).
//!
//! Protocol details come from the Brother "Raster Command Reference PT-E550W/P750W/P710BT",
//! version 1.02 ("Ref."), never from memory (NFR-13).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

pub mod command;
pub mod device;
pub mod packbits;
pub mod raster;
pub mod session;
pub mod status;
pub mod tape;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use device::{BROTHER_VENDOR_ID, DEVICES, DeviceFlags, DeviceInfo};
/// The transport interface the protocol runs over (NFR-14).
pub use pt_print_transport::{
    BluetoothConnector, Clock, DeviceDiscovery, PairedDevice, PairedState, SerialPortInfo,
    SerialPortKind, SystemClock, Transport, TransportError, UsbDeviceInfo, UsbDiscovery,
    UsbPortDetails, bluetooth_connector,
};
pub use raster::RasterImage;
pub use session::{
    Observer, Page, PageSettings, PrintError, Printing, Profile, Session, StatusReadError,
};
pub use status::{Status, StatusError, StatusKind};
pub use tape::{MaximumLength, TAPES, TapeInfo};
