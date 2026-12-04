//! Byte stream to the printer (NFA-12, layer "Transport").
//!
//! This crate knows nothing about Brother commands. It opens a connection, writes bytes, reads
//! bytes with a timeout and closes the connection. All hardware access of `pt-print` goes through
//! the [`Transport`] and [`DeviceDiscovery`] traits (NFA-14); the `testing` feature provides
//! scriptable implementations for tests.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

#[cfg(all(feature = "bluetooth", target_os = "linux"))]
mod bluetooth;
mod clock;
#[cfg(any(test, feature = "testing"))]
pub mod mock;
pub mod stream;
mod usb;

use std::time::Duration;

#[cfg(any(test, feature = "testing"))]
pub use clock::MockClock;
pub use clock::{Clock, SystemClock};
pub use usb::UsbDiscovery;

#[cfg(all(feature = "bluetooth", target_os = "linux"))]
pub use bluetooth::RfcommConnector;

/// Errors of the transport layer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// No matching device was found.
    #[error("device not found")]
    NotFound,
    /// The device exists but may not be opened (permissions).
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    /// No data arrived within the timeout.
    #[error("timeout")]
    Timeout,
    /// The connection was closed by the device.
    #[error("disconnected")]
    Disconnected,
    /// Any other I/O error.
    #[error("{0}")]
    Io(String),
}

/// A bidirectional byte stream to one printer.
pub trait Transport {
    /// Writes all bytes. An incomplete write is an error.
    ///
    /// # Errors
    /// [`TransportError`] if the bytes could not be written completely.
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError>;

    /// Reads up to `buf.len()` bytes; waits at most `timeout` for the first byte.
    ///
    /// Returns the number of bytes read (at least 1).
    ///
    /// # Errors
    /// [`TransportError::Timeout`] if nothing arrived in time, or another [`TransportError`].
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError>;

    /// Closes the connection.
    ///
    /// # Errors
    /// [`TransportError`] if closing failed.
    fn close(&mut self) -> Result<(), TransportError>;
}

/// Identification of a USB device as returned by [`DeviceDiscovery`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbDeviceInfo {
    /// USB vendor ID.
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// Bus number.
    pub bus: u8,
    /// Device address on the bus.
    pub address: u8,
}

/// Enumerates USB devices and opens them as [`Transport`].
pub trait DeviceDiscovery {
    /// Lists all USB devices.
    ///
    /// # Errors
    /// [`TransportError`] if the enumeration failed.
    fn devices(&mut self) -> Result<Vec<UsbDeviceInfo>, TransportError>;

    /// Opens a device from [`DeviceDiscovery::devices`].
    ///
    /// # Errors
    /// [`TransportError`] if the device could not be opened.
    fn open(&mut self, device: &UsbDeviceInfo) -> Result<Box<dyn Transport>, TransportError>;
}

/// Opens Bluetooth RFCOMM connections to paired printers (FA-BT-01).
pub trait BluetoothConnector {
    /// Connects to `address` (`XX:XX:XX:XX:XX:XX`) on RFCOMM `channel`.
    ///
    /// # Errors
    /// [`TransportError`] if the connection could not be made.
    fn connect(&mut self, address: &str, channel: u8)
    -> Result<Box<dyn Transport>, TransportError>;
}

/// The Bluetooth connector of builds without Bluetooth support (feature `bluetooth` off, or not
/// Linux): every connection fails.
#[derive(Debug, Default)]
pub struct NoBluetooth;

impl BluetoothConnector for NoBluetooth {
    fn connect(&mut self, _: &str, _: u8) -> Result<Box<dyn Transport>, TransportError> {
        Err(TransportError::Io(
            "bluetooth support is not available in this build".to_owned(),
        ))
    }
}

/// The Bluetooth connector of this build: RFCOMM on Linux with feature `bluetooth`, else
/// [`NoBluetooth`].
pub fn bluetooth_connector() -> Box<dyn BluetoothConnector> {
    #[cfg(all(feature = "bluetooth", target_os = "linux"))]
    {
        Box::new(RfcommConnector::new())
    }
    #[cfg(not(all(feature = "bluetooth", target_os = "linux")))]
    {
        Box::new(NoBluetooth)
    }
}
