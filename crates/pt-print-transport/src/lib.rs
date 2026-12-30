// SPDX-License-Identifier: GPL-3.0-only
//! Byte stream to the printer (NFR-12, layer "Transport").
//!
//! This crate knows nothing about Brother commands. It opens a connection, writes bytes, reads
//! bytes with a timeout and closes the connection. All hardware access of `pt-print` goes through
//! the [`Transport`] and [`DeviceDiscovery`] traits (NFR-14); the `testing` feature provides
//! scriptable implementations for tests.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![warn(missing_docs)]

#[cfg(all(feature = "bluetooth", target_os = "linux"))]
mod bluetooth;
#[cfg(all(feature = "bluetooth", target_os = "linux"))]
mod bluetoothctl;
mod clock;
mod device_path;
#[cfg(any(test, feature = "testing"))]
pub mod mock;
#[cfg(any(
    all(feature = "bluetooth", any(windows, target_os = "macos")),
    all(test, unix)
))]
mod serial;
pub mod stream;
#[cfg(not(windows))]
mod usb;
#[cfg(windows)]
mod windows;

use std::time::Duration;

#[cfg(any(test, feature = "testing"))]
pub use clock::MockClock;
pub use clock::{Clock, SystemClock};
#[cfg(not(windows))]
pub use usb::UsbDiscovery;
#[cfg(windows)]
pub use windows::UsbDiscovery;

#[cfg(all(feature = "bluetooth", target_os = "linux"))]
pub use bluetooth::RfcommConnector;
#[cfg(all(feature = "bluetooth", any(windows, target_os = "macos")))]
pub use serial::SerialConnector;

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
    /// The device refused the connection, e.g. no service on this RFCOMM channel (FR-BT-03:
    /// the channel search goes on); the text of the operating system.
    #[error("{0}")]
    Refused(String),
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDeviceInfo {
    /// USB vendor ID.
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// Bus number; 0 where the platform has none (Windows, FR-PLT-01).
    pub bus: u8,
    /// Device address on the bus.
    pub address: u8,
    /// USB serial number, if the device has one (FR-EXT-02); read without opening the device.
    pub serial: Option<String>,
    /// Whether this user may read and write the device node, checked without opening it
    /// (Linux, Brother devices only, FR-EXT-19); `None` where it is not checked.
    pub access: Option<bool>,
}

impl UsbDeviceInfo {
    /// The same device with serial number `serial` (FR-EXT-02, tests).
    #[must_use]
    pub fn with_serial(mut self, serial: &str) -> Self {
        self.serial = Some(serial.to_owned());
        self
    }

    /// The same device with the result of the access check (FR-EXT-19, tests).
    #[must_use]
    pub fn with_access(mut self, access: bool) -> Self {
        self.access = Some(access);
        self
    }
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

/// Opens Bluetooth RFCOMM connections to paired printers (FR-BT-01).
pub trait BluetoothConnector {
    /// Connects to `address` (`XX:XX:XX:XX:XX:XX`) on RFCOMM `channel`.
    ///
    /// # Errors
    /// [`TransportError`] if the connection could not be made.
    fn connect(&mut self, address: &str, channel: u8)
    -> Result<Box<dyn Transport>, TransportError>;

    /// Opens the serial port of a paired printer (Windows `COM5`, macOS `/dev/cu.…`;
    /// FR-PLT-02). Without support in this build every attempt fails.
    ///
    /// # Errors
    /// [`TransportError`] if the port could not be opened.
    fn open_port(&mut self, port: &str) -> Result<Box<dyn Transport>, TransportError> {
        let _ = port;
        Err(not_in_this_build("bluetooth serial ports are"))
    }

    /// The paired devices of any kind, for `--list-bluetooth` (Linux, FR-EXT-14); does not connect
    /// to them and gives up after `limit`.
    ///
    /// # Errors
    /// [`TransportError`] if the devices cannot be listed or this build cannot do it.
    fn paired(&mut self, limit: Duration) -> Result<Vec<PairedDevice>, TransportError> {
        let _ = limit;
        Err(not_in_this_build("bluetooth support is"))
    }

    /// The state of the paired device `address`, for `--list-bluetooth -v` (Linux, FR-EXT-19);
    /// does not connect to it and gives up after `limit`.
    ///
    /// # Errors
    /// [`TransportError`] if the state cannot be read or this build cannot do it.
    fn paired_state(
        &mut self,
        address: &str,
        limit: Duration,
    ) -> Result<PairedState, TransportError> {
        let _ = (address, limit);
        Err(not_in_this_build("bluetooth support is"))
    }

    /// The serial ports of the system, for `--list-ports` and the hints of FR-PLT-02 (Q-90).
    ///
    /// # Errors
    /// [`TransportError`] if the ports cannot be listed or this build has no serial ports.
    fn ports(&mut self) -> Result<Vec<SerialPortInfo>, TransportError> {
        Err(not_in_this_build("bluetooth serial ports are"))
    }
}

/// `what` with its verb is not available in this build.
fn not_in_this_build(what: &str) -> TransportError {
    TransportError::Io(format!("{what} not available in this build"))
}

/// `text` of a device without control characters: the device chooses it.
#[cfg_attr(not(feature = "bluetooth"), allow(dead_code))]
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// A device paired with this computer (FR-EXT-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedDevice {
    /// Bluetooth address (`XX:XX:XX:XX:XX:XX`).
    pub address: String,
    /// The name of the device, without control characters.
    pub name: String,
}

/// What BlueZ knows about a paired device, without connecting to it (FR-EXT-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct PairedState {
    /// Connected now, e.g. while another program prints.
    pub connected: bool,
    /// Trusted: the device may connect without asking.
    pub trusted: bool,
    /// The device offers the Serial Port Profile, which RFCOMM printing needs.
    pub serial_port: bool,
}

/// A serial port of the system (FR-PLT-02, Q-90).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialPortInfo {
    /// Name to use with `--bt-port` (`COM5`, `/dev/cu.…`).
    pub name: String,
    /// What the system knows about the port.
    pub kind: SerialPortKind,
    /// The USB device of a USB port, as `serialport` reports it (FR-EXT-19).
    pub usb: Option<UsbPortDetails>,
    /// Windows: the address of the paired device of an outgoing Bluetooth port, from the device
    /// instance ID (`EC:79:49:00:11:22`, FR-EXT-19).
    pub address: Option<String>,
}

impl SerialPortInfo {
    /// A port without details.
    pub fn new(name: impl Into<String>, kind: SerialPortKind) -> Self {
        Self {
            name: name.into(),
            kind,
            usb: None,
            address: None,
        }
    }
}

/// The USB device of a serial port (FR-EXT-19); the texts without control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbPortDetails {
    /// Vendor ID.
    pub vendor_id: u16,
    /// Product ID.
    pub product_id: u16,
    /// Manufacturer, as the device reports it.
    pub manufacturer: Option<String>,
    /// Product, as the device reports it.
    pub product: Option<String>,
}

/// Kind of a serial port (FR-PLT-02, Q-90, Q-163).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialPortKind {
    /// Not a Bluetooth port, or the system does not say.
    Other,
    /// A Bluetooth port of unknown direction (macOS).
    Bluetooth,
    /// Windows: connects to the paired device; the port to print with.
    BluetoothOutgoing,
    /// Windows: waits for a connection from the device.
    BluetoothIncoming,
}

/// The Bluetooth connector of builds without Bluetooth support (feature `bluetooth` off, or not
/// Linux): every connection fails.
#[derive(Debug, Default)]
pub struct NoBluetooth;

impl BluetoothConnector for NoBluetooth {
    fn connect(&mut self, _: &str, _: u8) -> Result<Box<dyn Transport>, TransportError> {
        Err(not_in_this_build("bluetooth support is"))
    }
}

/// The Bluetooth connector of this build with feature `bluetooth`: RFCOMM on Linux, serial
/// ports on Windows and macOS (FR-PLT-02); else [`NoBluetooth`].
pub fn bluetooth_connector() -> Box<dyn BluetoothConnector> {
    #[cfg(all(feature = "bluetooth", target_os = "linux"))]
    {
        Box::new(RfcommConnector::new())
    }
    #[cfg(all(feature = "bluetooth", any(windows, target_os = "macos")))]
    {
        Box::new(SerialConnector::new())
    }
    #[cfg(not(all(
        feature = "bluetooth",
        any(target_os = "linux", target_os = "macos", windows)
    )))]
    {
        Box::new(NoBluetooth)
    }
}
