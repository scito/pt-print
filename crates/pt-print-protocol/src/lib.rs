//! Brother P-Touch raster protocol (NFA-12, layer "Protocol"; NFA-13).
//!
//! Device table (spec appendix A), tape table (appendix B) and the status reply (appendix C,
//! Ref. 4 "ESC i S"). Commands, raster encoding and the print session follow in milestone M3.
//!
//! Protocol details come from the Brother "Raster Command Reference PT-E550W/P750W/P710BT",
//! version 1.02 ("Ref."), never from memory (NFA-13).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

pub mod device;
pub mod status;
pub mod tape;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use device::{BROTHER_VENDOR_ID, DEVICES, DeviceFlags, DeviceInfo};
/// The transport interface the protocol runs over (NFA-14).
pub use pt_print_transport::{Transport, TransportError};
pub use status::{Status, StatusError};
pub use tape::{TAPES, TapeInfo};
