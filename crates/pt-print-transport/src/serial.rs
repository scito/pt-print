//! Bluetooth over the serial port of a paired printer on macOS (`/dev/cu.…`, FA-PLT-02).
//!
//! macOS offers the printer's Serial Port Profile as a serial device after pairing; the system
//! chooses the channel. The port is switched to raw mode (no line discipline: the raster data is
//! binary) and read with `poll` for the timeout. Only safe POSIX calls of `nix`. The code is
//! POSIX, so it is tested on every Unix with a pseudo terminal; the connector is used on macOS.
//! The printer itself is not covered by automatic tests; see `docs/device-tests.md`.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::fd::AsFd as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::time::Duration;

use nix::errno::Errno;
use nix::fcntl::OFlag;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::termios::{ControlFlags, SetArg, cfmakeraw, tcdrain, tcgetattr, tcsetattr};

use crate::stream::{ByteStream, StreamTransport};
use crate::{BluetoothConnector, Transport, TransportError};

/// Opens the serial ports of paired printers (FA-PLT-02); RFCOMM addresses are not supported.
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
}

/// A serial port in raw mode.
#[derive(Debug)]
pub(crate) struct SerialPort(File);

impl SerialPort {
    /// Opens `path` (not as controlling terminal) and switches it to raw mode.
    pub(crate) fn open(path: &str) -> Result<Self, TransportError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(OFlag::O_NOCTTY.bits())
            .open(path)
            .map_err(|error| io_error(&error))?;
        let mut termios = tcgetattr(file.as_fd()).map_err(errno)?;
        cfmakeraw(&mut termios);
        // no modem lines on a Bluetooth port; enable the receiver
        termios.control_flags |= ControlFlags::CLOCAL | ControlFlags::CREAD;
        tcsetattr(file.as_fd(), SetArg::TCSANOW, &termios).map_err(errno)?;
        Ok(Self(file))
    }
}

impl ByteStream for SerialPort {
    fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.0.write_all(data).map_err(|error| io_error(&error))
    }

    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let timeout = PollTimeout::try_from(timeout).unwrap_or(PollTimeout::MAX);
        loop {
            let mut fds = [PollFd::new(self.0.as_fd(), PollFlags::POLLIN)];
            match poll(&mut fds, timeout) {
                Ok(0) => return Err(TransportError::Timeout),
                Ok(_) => break,
                Err(Errno::EINTR) => {}
                Err(error) => return Err(errno(error)),
            }
        }
        match self.0.read(buf) {
            Ok(count) => Ok(count),
            Err(error) => Err(io_error(&error)),
        }
    }

    /// Waits until everything is sent; the port is closed when dropped.
    fn shutdown(&mut self) -> Result<(), TransportError> {
        tcdrain(self.0.as_fd()).map_err(errno)
    }
}

fn errno(error: Errno) -> TransportError {
    io_error(&io::Error::from(error))
}

fn io_error(error: &io::Error) -> TransportError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => TransportError::PermissionDenied(error.to_string()),
        io::ErrorKind::NotFound => TransportError::NotFound,
        io::ErrorKind::BrokenPipe
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted => TransportError::Disconnected,
        _ => TransportError::Io(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::os::fd::OwnedFd;

    use nix::pty::openpty;
    use nix::unistd::ttyname;

    use super::*;

    /// A pseudo terminal: the "printer" side (master) and the path of the port (slave).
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
    fn fa_plt_02_raw_bytes_both_ways() {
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
    fn fa_plt_02_read_timeout() {
        let (_printer, path, _slave) = pty();
        let mut port = SerialPort::open(&path).unwrap();
        let mut buf = [0u8; 32];
        assert_eq!(
            port.read_some(&mut buf, Duration::from_millis(50)),
            Err(TransportError::Timeout)
        );
    }

    #[test]
    fn fa_plt_02_missing_port() {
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
