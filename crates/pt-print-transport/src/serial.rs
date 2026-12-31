// SPDX-License-Identifier: GPL-3.0-only
//! Bluetooth over the serial port of a paired printer on Windows and macOS (`COM5`,
//! `/dev/cu.…`, FR-PLT-02), with the crate `serialport` (ADR 0014).
//!
//! The system offers the printer's Serial Port Profile as a serial port after pairing and chooses
//! the channel. `serialport` opens the port exclusively in raw mode (8N1, no flow control) and
//! reads and writes with a timeout. The code is tested on every Unix with a pseudo terminal; the
//! printer itself is not covered by automatic tests, see `docs/device-tests.md`.
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use std::io::{self, Read as _, Write as _};
use std::time::Duration;

use serialport::ErrorKind;

use crate::device_path::SystemPort;
use crate::stream::{self, ByteStream, StreamTransport};
use crate::{
    BluetoothConnector, SerialPortInfo, SerialPortKind, Transport, TransportError, UsbPortDetails,
    printable,
};

/// Line speed of the port. A Bluetooth port ignores it, but `serialport` needs one.
///
/// The tests on macOS use 0, which leaves the speed alone: `serialport` sets it there with an ioctl
/// that pseudo terminals reject (`ENOTTY`, "Not a typewriter").
const BAUD_RATE: u32 = if cfg!(all(test, target_os = "macos")) {
    0
} else {
    115_200
};

/// How long one write may wait; writes to the printer must not time out like reads do.
const WRITE_TIMEOUT: Duration = Duration::from_secs(60);

/// Opens the serial ports of paired printers (FR-PLT-02); RFCOMM addresses are not supported.
#[derive(Debug, Default)]
pub struct SerialConnector;

impl SerialConnector {
    /// Creates the connector.
    pub fn new() -> Self {
        Self
    }
}

impl BluetoothConnector for SerialConnector {
    fn connect(&mut self, _: &str, _: u8) -> Result<Box<dyn Transport>, TransportError> {
        Err(TransportError::Io(
            "bluetooth addresses are not supported on this platform, use --bt-port".to_owned(),
        ))
    }

    fn open_port(&mut self, port: &str) -> Result<Box<dyn Transport>, TransportError> {
        Ok(Box::new(StreamTransport::new(SerialPort::open(port)?)))
    }

    fn ports(&mut self) -> Result<Vec<SerialPortInfo>, TransportError> {
        Ok(port_list(
            serialport::available_ports().map_err(port_error)?,
            &system_ports(),
        ))
    }
}

/// The ports that Windows knows with their kind; `serialport` only recognizes USB ports there
/// (Q-163). Empty on macOS, or if the query fails: then the ports are listed without a mark.
fn system_ports() -> Vec<SystemPort> {
    #[cfg(windows)]
    return crate::windows::bluetooth_ports().unwrap_or_default();
    #[cfg(not(windows))]
    Vec::new()
}

/// The ports to show (Q-90): macOS lists every port twice, as `/dev/cu.…` (to use) and as
/// `/dev/tty.…` (waits for carrier); only the first is shown. With the details for `-v`
/// (FR-EXT-19).
fn port_list(ports: Vec<serialport::SerialPortInfo>, known: &[SystemPort]) -> Vec<SerialPortInfo> {
    ports
        .into_iter()
        .filter(|port| !port.port_name.starts_with("/dev/tty."))
        .map(|port| {
            let system = known
                .iter()
                .find(|system| system.name.eq_ignore_ascii_case(&port.port_name));
            let kind = match (system, &port.port_type) {
                (Some(system), _) => system.kind,
                (None, serialport::SerialPortType::BluetoothPort) => SerialPortKind::Bluetooth,
                (None, _) => SerialPortKind::Other,
            };
            let usb = match port.port_type {
                serialport::SerialPortType::UsbPort(usb) => Some(UsbPortDetails {
                    vendor_id: usb.vid,
                    product_id: usb.pid,
                    manufacturer: usb.manufacturer.as_deref().and_then(text),
                    product: usb.product.as_deref().and_then(text),
                }),
                _ => None,
            };
            SerialPortInfo {
                name: port.port_name,
                kind,
                usb,
                address: system.and_then(|system| system.address.clone()),
            }
        })
        .collect()
}

/// A text of the device without control characters; `None` if nothing is left.
fn text(value: &str) -> Option<String> {
    let text = printable(value);
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// A serial port; the timeout is set before each read and write.
pub(crate) struct SerialPort {
    port: Box<dyn serialport::SerialPort>,
    timeout: Duration,
}

impl std::fmt::Debug for SerialPort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerialPort")
            .field("name", &self.port.name())
            .finish_non_exhaustive()
    }
}

impl SerialPort {
    /// Opens `port`; on Windows `COM5` and `\\.\COM5` both work.
    pub(crate) fn open(port: &str) -> Result<Self, TransportError> {
        let port = serialport::new(port, BAUD_RATE)
            .timeout(WRITE_TIMEOUT)
            .open()
            .map_err(port_error)?;
        Ok(Self {
            port,
            timeout: WRITE_TIMEOUT,
        })
    }

    fn set_timeout(&mut self, timeout: Duration) -> Result<(), TransportError> {
        if self.timeout != timeout {
            self.port.set_timeout(timeout).map_err(port_error)?;
            self.timeout = timeout;
        }
        Ok(())
    }
}

impl ByteStream for SerialPort {
    fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.set_timeout(WRITE_TIMEOUT)?;
        self.port.write_all(data).map_err(|error| io_error(&error))
    }

    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        self.set_timeout(timeout)?;
        loop {
            match self.port.read(buf) {
                Ok(count) => return Ok(count),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(io_error(&error)),
            }
        }
    }

    /// Waits until everything is sent; the port is closed when dropped.
    fn shutdown(&mut self) -> Result<(), TransportError> {
        self.set_timeout(WRITE_TIMEOUT)?;
        self.port.flush().map_err(|error| io_error(&error))
    }
}

fn port_error(error: serialport::Error) -> TransportError {
    match error.kind {
        ErrorKind::Io(kind) => io_error(&io::Error::new(kind, error.description)),
        // also a port that another program has open (`ERROR_ACCESS_DENIED`, `EBUSY`): the text of
        // the system tells it from a missing one
        ErrorKind::NoDevice | ErrorKind::InvalidInput | ErrorKind::Unknown => {
            TransportError::Io(error.description)
        }
    }
}

/// [`stream::io_error`] and what only a serial port reports.
fn io_error(error: &io::Error) -> TransportError {
    match error.kind() {
        // `serialport` on Windows: a write that timed out wrote 0 bytes (Q-164)
        io::ErrorKind::TimedOut | io::ErrorKind::WriteZero => TransportError::Timeout,
        io::ErrorKind::NotFound => TransportError::NotFound,
        _ => stream::io_error(error),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs::File;
    use std::os::fd::{AsFd as _, OwnedFd};

    use nix::pty::openpty;
    use nix::unistd::ttyname;

    use super::*;

    /// A pseudo terminal: the "printer" side (master) and the path of the port (slave).
    #[allow(clippy::unwrap_used)]
    fn pty() -> (File, String, OwnedFd) {
        let pty = openpty(None, None).unwrap();
        let path = ttyname(pty.slave.as_fd()).unwrap();
        (
            File::from(pty.master),
            path.to_string_lossy().into_owned(),
            pty.slave,
        )
    }

    #[test]
    fn fr_plt_02_raw_bytes_both_ways() {
        let (mut printer, path, _slave) = pty();
        let mut port = StreamTransport::new(SerialPort::open(&path).unwrap());
        // binary data unchanged: no CR/LF translation, no echo
        let data = [0x1b, b'@', b'\n', 0x00, b'\r', 0xff];
        port.write(&data).unwrap();
        let mut received = [0u8; 6];
        printer.read_exact(&mut received).unwrap();
        assert_eq!(received, data);
        // a status reply in two pieces is read as a whole
        printer.write_all(&[0x80; 20]).unwrap();
        printer.write_all(&[0x81; 12]).unwrap();
        let mut status = [0u8; 32];
        assert_eq!(port.read(&mut status, Duration::from_secs(2)), Ok(32));
        assert_eq!((status[0], status[31]), (0x80, 0x81));
        port.close().unwrap();
    }

    #[test]
    fn fr_plt_02_read_timeout() {
        let (_printer, path, _slave) = pty();
        let mut port = SerialPort::open(&path).unwrap();
        let mut buf = [0u8; 32];
        assert_eq!(
            port.read_some(&mut buf, Duration::from_millis(50)),
            Err(TransportError::Timeout)
        );
    }

    #[test]
    fn q_164_write_without_progress_is_a_timeout() {
        assert_eq!(
            io_error(&io::ErrorKind::WriteZero.into()),
            TransportError::Timeout
        );
    }

    #[test]
    fn fr_plt_02_port_is_exclusive() {
        let (_printer, path, _slave) = pty();
        let _first = SerialPort::open(&path).unwrap();
        // busy, not missing
        let error = SerialPort::open(&path).unwrap_err();
        assert!(matches!(error, TransportError::Io(_)), "{error:?}");
        assert_ne!(error.to_string(), TransportError::NotFound.to_string());
    }

    #[test]
    fn q_90_port_list() {
        let info = |name: &str, port_type| serialport::SerialPortInfo {
            port_name: name.to_owned(),
            port_type,
        };
        let ports = vec![
            info(
                "/dev/cu.PT-P710BT",
                serialport::SerialPortType::BluetoothPort,
            ),
            info(
                "/dev/tty.PT-P710BT",
                serialport::SerialPortType::BluetoothPort,
            ),
            info("COM3", serialport::SerialPortType::PciPort),
        ];
        let ports = port_list(ports, &[]);
        assert_eq!(
            ports,
            [
                SerialPortInfo::new("/dev/cu.PT-P710BT", SerialPortKind::Bluetooth),
                SerialPortInfo::new("COM3", SerialPortKind::Other),
            ]
        );
    }

    /// Windows: `serialport` reports Bluetooth ports as unknown, the system knows their kind.
    #[test]
    fn q_163_port_list_with_the_kinds_of_the_system() {
        let ports = ["COM1", "COM3", "COM4"].map(|name| serialport::SerialPortInfo {
            port_name: name.to_owned(),
            port_type: serialport::SerialPortType::Unknown,
        });
        let system = |name: &str, kind, address: Option<&str>| SystemPort {
            name: name.to_owned(),
            kind,
            address: address.map(str::to_owned),
        };
        let known = [
            system(
                "COM3",
                SerialPortKind::BluetoothOutgoing,
                Some("EC:79:49:00:11:22"),
            ),
            system("com4", SerialPortKind::BluetoothIncoming, None),
        ];
        let kinds: Vec<_> = port_list(ports.to_vec(), &known)
            .into_iter()
            .map(|port| (port.name, port.kind, port.address))
            .collect();
        assert_eq!(
            kinds,
            [
                ("COM1".to_owned(), SerialPortKind::Other, None),
                (
                    "COM3".to_owned(),
                    SerialPortKind::BluetoothOutgoing,
                    Some("EC:79:49:00:11:22".to_owned())
                ),
                ("COM4".to_owned(), SerialPortKind::BluetoothIncoming, None),
            ]
        );
    }

    /// `-v`: the USB device of a USB port, its texts without control characters (FR-EXT-19).
    #[test]
    fn fr_ext_19_usb_port_details() {
        let usb = |manufacturer: Option<&str>, product: Option<&str>| {
            serialport::SerialPortType::UsbPort(serialport::UsbPortInfo {
                vid: 0x0403,
                pid: 0x6001,
                serial_number: Some("A50285BI".to_owned()),
                manufacturer: manufacturer.map(str::to_owned),
                product: product.map(str::to_owned),
            })
        };
        let ports = vec![
            serialport::SerialPortInfo {
                port_name: "COM7".to_owned(),
                port_type: usb(Some("FTDI"), Some("FT232R\u{1b}[2J USB UART\n")),
            },
            serialport::SerialPortInfo {
                port_name: "COM8".to_owned(),
                port_type: usb(None, Some(" \u{7}")),
            },
        ];
        let details: Vec<_> = port_list(ports, &[])
            .into_iter()
            .map(|port| port.usb)
            .collect();
        assert_eq!(
            details,
            [
                Some(UsbPortDetails {
                    vendor_id: 0x0403,
                    product_id: 0x6001,
                    manufacturer: Some("FTDI".to_owned()),
                    product: Some("FT232R[2J USB UART".to_owned()),
                }),
                Some(UsbPortDetails {
                    vendor_id: 0x0403,
                    product_id: 0x6001,
                    manufacturer: None,
                    product: None,
                }),
            ]
        );
    }

    #[test]
    fn fr_plt_02_missing_port() {
        assert_eq!(
            SerialPort::open("/dev/pt-print-no-such-port").unwrap_err(),
            TransportError::NotFound
        );
        assert!(
            SerialConnector::new()
                .connect("EC:79:49:12:34:56", 1)
                .is_err()
        );
    }
}
